//! VCRR F10 Command Deck: 100% original left-docked vertical-rail settings UI.
//!
//! Architecture:
//! - Left-docked (`LEFT_MARGIN = 22px`) so the center and right ~65% of the live
//!   game viewport remain completely clear while tuning graphics, RT, and fixes.
//! - Left Vertical Navigation Rail (`144px`, deep obsidian `#060A11`):
//!   - Geometric `VCRR by sh4rron` top mark
//!   - Numbered vertical category tabs (`01 DISPLAY` .. `06 SYSTEM`)
//!   - Bottom live telemetry dock (FPS, frame time, VRAM bar, GPU %, active pipeline)
//! - Right Settings Workspace (`504px`, midnight-slate `#0B111C`):
//!   - Category header with limiter tag & item counter
//!   - 14-row flat list with hairline separators and original VCRR widgets:
//!     dual-segment `[ OFF | ON ]` rocker switches, sharp segmented value editors,
//!     and flat linear bar sliders with rectangular thumbs and `RST` buttons
//!   - Bottom inspector strip with description, apply-timing notice & live status
//!   - Compact keycap hint footer
//!
//! Zero CPU/GPU work when hidden; painted off-present into premultiplied RGBA.

use std::sync::atomic::Ordering;
use std::sync::Mutex;

use super::canvas::{Canvas, FontStyle, Rect, TextAlign};
use super::theme::{GlassTheme, blend, rgba};
use super::vcrr_perf::draw_text;
use super::vcrr_signature::{
    BABY_BLUE, BABY_BLUE_DEEP, BABY_BLUE_LIGHT, CARD_BG, STATUS_AMBER, STATUS_CORAL, STATUS_GREEN,
    TEXT_ICE, TEXT_MUTED, TEXT_WHITE,
};
use super::{Band, Panel, Place, Row, Span, Tone};

// ============================================================================
// VCRR Command Deck Palette & Geometry Constants
// ============================================================================

/// Left-docked Command Deck logical dimensions at 1080p (`scale = 1.0`).
pub(crate) const SHELL_W: f32 = 648.0;
pub(crate) const SHELL_H: f32 = 824.0;
const SHADOW_PAD: f32 = 16.0;
const LEFT_MARGIN: f32 = 22.0;
const RAIL_W: f32 = 144.0;
const SHELL_RADIUS: f32 = 10.0;
const CTRL_RADIUS: f32 = 4.0;
const VISIBLE_ROWS: usize = 14;

const OBSIDIAN_RAIL: [u8; 3] = [6, 10, 17];
const SLATE_WORK: [u8; 3] = [11, 17, 28];
const INSPECTOR_BG: [u8; 3] = [7, 12, 20];
const FOOTER_BG: [u8; 3] = [5, 8, 15];
const ROW_SELECTED_BG: [u8; 3] = [19, 36, 59];
const ROW_HOVER_BG: [u8; 3] = [16, 28, 46];
const CTRL_WELL_BG: [u8; 3] = [8, 14, 24];
const CTRL_BORDER: [u8; 3] = [36, 54, 78];
const ROCKER_OFF_BG: [u8; 3] = [34, 50, 72];
const HAIRLINE_RGB: [u8; 3] = [28, 44, 66];
const KEYCAP_BG: [u8; 3] = [16, 26, 42];
const DIM_INDEX_RGB: [u8; 3] = [78, 102, 128];

/// Live GPU/system telemetry displayed in the left rail telemetry dock.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct TelemetrySnapshot {
    pub(crate) fps: Option<f32>,
    pub(crate) frame_ms: Option<f32>,
    pub(crate) gpu_busy: Option<f32>,
    pub(crate) vram_used_gb: Option<f32>,
    pub(crate) vram_budget_gb: Option<f32>,
    pub(crate) output_label: Option<String>,
    pub(crate) upscaler_badge: Option<String>,
    pub(crate) fg_badge: Option<String>,
    pub(crate) rt_badge: Option<String>,
    pub(crate) hdr_badge: Option<String>,
}

impl TelemetrySnapshot {
    /// Captures live runtime telemetry from the GPU layer without blocking or
    /// issuing heavy queries on the present thread.
    pub(crate) fn capture_live() -> Self {
        let sample = super::advisor::latest_sample();
        let perf_rate = super::perf::latest_rate();
        let (fps, frame_ms) = match perf_rate {
            Some((f, ms)) if f.is_finite() && f > 0.0 => (Some(f), Some(ms)),
            _ => match sample.and_then(|s| s.fps).filter(|f| f.is_finite() && *f > 0.0) {
                Some(f) => (Some(f), Some(1000.0 / f)),
                None => (None, None),
            },
        };
        let gpu_busy = sample
            .and_then(|s| s.gpu_busy)
            .or_else(super::perf::gpu_busy)
            .filter(|b| b.is_finite());

        let (vram_used_gb, vram_budget_gb) = match sample.and_then(|s| s.vram) {
            Some(u) if u.budget > 0 => (
                Some(u.used as f32 / (1u64 << 30) as f32),
                Some(u.budget as f32 / (1u64 << 30) as f32),
            ),
            _ => (None, None),
        };

        let output_label = crate::dlss::dispatch_sizes()
            .map(|[rw, rh, ow, oh]| {
                if rw == ow && rh == oh {
                    format!("Native {}", short_res(ow, oh))
                } else {
                    format!("{} -> {}", short_res(rw, rh), short_res(ow, oh))
                }
            })
            .or_else(|| crate::dlss::output_size().map(|(ow, oh)| short_res(ow, oh)));

        let upscaler_badge = crate::dlss::active_preset().map(|preset| format!("DLSS {preset}"));

        let fg_badge = fg_badge(
            crate::xefg::badge(),
            crate::dlssfg::generated_each(),
            crate::dlssfg::running().map_or("FG", crate::dlssfg::Generator::name),
        );

        let rt_badge = if sample.is_some_and(|s| s.ray_reconstruction) {
            Some("RR ON".to_owned())
        } else if sample.is_some_and(|s| s.neural_rendering) {
            Some("NR ON".to_owned())
        } else {
            None
        };

        let hdr_badge = crate::hdr::hdr_active().then(|| "HDR10".to_owned());

        Self {
            fps,
            frame_ms,
            gpu_busy,
            vram_used_gb,
            vram_budget_gb,
            output_label,
            upscaler_badge,
            fg_badge,
            rt_badge,
            hdr_badge,
        }
    }
}

fn short_res(w: u32, h: u32) -> String {
    match (w, h) {
        (3840, 2160) => "4K".to_owned(),
        (2560, 1440) => "1440p".to_owned(),
        (3440, 1440) => "3440x1440".to_owned(),
        (1920, 1080) => "1080p".to_owned(),
        (1280, 720) => "720p".to_owned(),
        _ => format!("{w}x{h}"),
    }
}

/// Interactive visual control rendered on the right half of a setting row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RowControl {
    /// Sharp dual-segment rocker switch (`[ OFF | ON ]`).
    Toggle { on: bool, is_default: bool },
    /// Crisp bordered choice box (`borderless`, `quality`, `dlss`, etc.).
    Choice { value: String },
    /// Active inline segmented selector (`< value >`) with baby-blue chevrons.
    SegmentedEdit { value: String },
    /// Linear bar slider with numeric readout and flat `RST` button.
    Slider {
        value_text: String,
        fraction: f32,
        start_col: u16,
        end_col: u16,
        reset_col: u16,
        reset_enabled: bool,
        editing: bool,
    },
    /// Environment-locked option (`VCRR_*` override).
    EnvLocked { value: String },
    /// Live key/mouse rebind capture state.
    RebindListening { prompt: String },
}

/// One visible setting entry in the workspace list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MenuRowView {
    pub(crate) label: String,
    pub(crate) control: RowControl,
    pub(crate) when_text: String,
    pub(crate) when_tone: Tone,
    pub(crate) selected: bool,
    pub(crate) hovered: bool,
}

/// One keycap + label pair in the bottom hint footer bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HintItem {
    pub(crate) key: String,
    pub(crate) action: String,
}

/// Semantic, theme-independent model rendered by [`render_menu`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MenuModel {
    pub(crate) tabs: Vec<String>,
    pub(crate) active_tab: usize,
    pub(crate) hovered_tab: Option<usize>,
    pub(crate) page_subtitle: String,
    pub(crate) cursor_one_based: usize,
    pub(crate) total_items: usize,
    pub(crate) scroll_top: usize,
    pub(crate) rows: Vec<MenuRowView>,
    pub(crate) selected_about: String,
    pub(crate) selected_effect: String,
    pub(crate) effect_tone: Tone,
    pub(crate) status_note: String,
    pub(crate) status_tone: Tone,
    pub(crate) limiter_text: String,
    pub(crate) limiter_tone: Tone,
    pub(crate) hints: Vec<HintItem>,
    pub(crate) telemetry: TelemetrySnapshot,
}

/// Routes the middle slot to the VCRR renderer.
pub(crate) fn is_settings_menu(panel: &Panel) -> bool {
    is_f10(panel) || is_screenshot_toast(panel)
}

pub(crate) fn is_f10(panel: &Panel) -> bool {
    panel.columns >= 70
        && panel.rows.first().is_some_and(|r| {
            r.band == Band::Title
                && r.spans.len() >= 2
                && r.spans[0].text.eq_ignore_ascii_case("Settings")
        })
        && panel.rows.iter().filter(|r| r.band == Band::Rule).count() >= 2
}

impl MenuModel {
    /// Parses a live [`Panel`] from `vcrr-pc` into a structured [`MenuModel`].
    pub(crate) fn from_panel(panel: &Panel, telemetry: TelemetrySnapshot) -> Option<Self> {
        if !is_f10(panel) {
            return None;
        }
        // Row 0: Title bar with tabs.
        let mut tabs = Vec::new();
        let mut active_tab = 0usize;
        for span in panel.rows[0].spans.iter().skip(1) {
            let trimmed = span.text.trim();
            let is_active =
                (trimmed.starts_with('[') && trimmed.ends_with(']')) || span.tone == Tone::Value;
            let name = trimmed
                .strip_prefix('[')
                .and_then(|s| s.strip_suffix(']'))
                .unwrap_or(trimmed)
                .trim()
                .to_owned();
            if is_active {
                active_tab = tabs.len();
            }
            tabs.push(name);
        }
        if tabs.is_empty() {
            return None;
        }

        // Locate rule indices separating header, rows, inspector, and footer hints.
        let mut rules = panel
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| (r.band == Band::Rule).then_some(i));
        let r0 = rules.next()?;
        let r1 = rules.next()?;
        let r2 = rules.next().unwrap_or(panel.rows.len());

        // Header rows between title and first rule: Limiter + page subtitle/counter.
        let mut limiter_text = "measuring...".to_owned();
        let mut limiter_tone = Tone::Dim;
        let mut page_subtitle = String::new();
        let mut cursor_one_based = 1usize;
        let mut total_items = 0usize;

        for row in &panel.rows[1..r0] {
            if let Some(first) = row.spans.first() {
                if first.text.trim().eq_ignore_ascii_case("Limiter:") {
                    if let Some(val) = row.spans.get(1) {
                        limiter_text = val.text.trim().to_owned();
                        limiter_tone = val.tone;
                    }
                } else {
                    page_subtitle = first.text.trim().to_owned();
                    if let Some(counter) = row.spans.get(1)
                        && let Some((a, b)) = counter.text.trim().split_once('/')
                    {
                        cursor_one_based = a.trim().parse().unwrap_or(1);
                        total_items = b.trim().parse().unwrap_or(0);
                    }
                }
            }
        }

        // Visible setting rows between r0 and r1.
        let mut rows = Vec::with_capacity(VISIBLE_ROWS);
        let mut selected_in_view = 0usize;
        for row in &panel.rows[r0 + 1..r1] {
            match row.band {
                Band::Slider {
                    selected,
                    start,
                    end,
                    mark,
                } => {
                    let label = row
                        .spans
                        .first()
                        .map_or_else(String::new, |s| s.text.trim().to_owned());
                    let value_text = row
                        .spans
                        .get(1)
                        .map_or_else(String::new, |s| s.text.trim().to_owned());
                    let reset_span = row.spans.get(2);
                    let reset_col = reset_span.map_or(60, |s| s.column);
                    let reset_enabled = reset_span.is_some_and(|s| s.tone != Tone::Dim);
                    let (when_text, when_tone) = row
                        .spans
                        .get(3)
                        .map_or_else(|| ("now".to_owned(), Tone::Now), |s| {
                            (s.text.trim().to_owned(), s.tone)
                        });
                    if selected {
                        selected_in_view = rows.len();
                    }
                    rows.push(MenuRowView {
                        label,
                        control: RowControl::Slider {
                            value_text,
                            fraction: f32::from(mark) / f32::from(u16::MAX),
                            start_col: start,
                            end_col: end,
                            reset_col,
                            reset_enabled,
                            editing: selected,
                        },
                        when_text,
                        when_tone,
                        selected,
                        hovered: false,
                    });
                }
                Band::Plain | Band::Selected => {
                    if row.spans.is_empty() {
                        continue;
                    }
                    let selected = row.band == Band::Selected;
                    if selected {
                        selected_in_view = rows.len();
                    }
                    let label = row.spans[0].text.trim().to_owned();
                    let val_span = row.spans.get(1);
                    let when_span = row.spans.get(2);
                    let val_text = val_span.map_or("", |s| s.text.trim());
                    let val_tone = val_span.map_or(Tone::Value, |s| s.tone);
                    let when_text = when_span.map_or_else(String::new, |s| s.text.trim().to_owned());
                    let when_tone = when_span.map_or(Tone::Dim, |s| s.tone);

                    let control = classify_row_control(val_text, val_tone, &when_text);
                    rows.push(MenuRowView {
                        label,
                        control,
                        when_text,
                        when_tone,
                        selected,
                        hovered: false,
                    });
                }
                _ => {}
            }
        }

        if total_items == 0 {
            total_items = rows.len();
        }
        let scroll_top = cursor_one_based
            .saturating_sub(1)
            .saturating_sub(selected_in_view);

        // Inspector rows between r1 and r2: 2 about lines, 2 effect lines, 1 status line.
        let inspector = &panel.rows[r1 + 1..r2.min(panel.rows.len())];
        let join_lines = |slice: &[super::Row]| -> (String, Tone) {
            let mut out = String::new();
            let mut tone = Tone::Text;
            for r in slice {
                if let Some(s) = r.spans.first() {
                    let t = s.text.trim();
                    if !t.is_empty() {
                        if out.is_empty() {
                            tone = s.tone;
                        } else {
                            out.push(' ');
                        }
                        out.push_str(t);
                    }
                }
            }
            (out, tone)
        };
        let about_end = inspector.len().min(2);
        let effect_end = inspector.len().min(4);
        let (selected_about, _) = join_lines(&inspector[..about_end]);
        let (selected_effect, effect_tone) = join_lines(&inspector[about_end..effect_end]);
        let (status_note, status_tone) = if inspector.len() > 4 {
            join_lines(&inspector[4..])
        } else {
            (String::new(), Tone::Dim)
        };

        // Footer hints after r2.
        let hints_raw = panel
            .rows
            .get(r2 + 1)
            .and_then(|r| r.spans.first())
            .map_or("", |s| s.text.trim());
        let hints = parse_hints(hints_raw);

        Some(Self {
            tabs,
            active_tab,
            hovered_tab: None,
            page_subtitle,
            cursor_one_based,
            total_items,
            scroll_top,
            rows,
            selected_about,
            selected_effect,
            effect_tone,
            status_note,
            status_tone,
            limiter_text,
            limiter_tone,
            hints,
            telemetry,
        })
    }

    pub(crate) fn selected_row(&self) -> Option<&MenuRowView> {
        self.rows.iter().find(|r| r.selected).or_else(|| self.rows.first())
    }
}

fn classify_row_control(val_text: &str, val_tone: Tone, when_text: &str) -> RowControl {
    if when_text.eq_ignore_ascii_case("listening")
        || (val_text.starts_with('[') && val_text.contains("Press"))
    {
        return RowControl::RebindListening {
            prompt: val_text
                .trim_matches(|c| c == '[' || c == ']')
                .trim()
                .to_owned(),
        };
    }
    if let Some(inner) = val_text
        .strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
    {
        return RowControl::SegmentedEdit {
            value: inner.trim().to_owned(),
        };
    }
    if val_tone == Tone::Fixed || when_text.eq_ignore_ascii_case("environment") {
        return RowControl::EnvLocked {
            value: val_text.to_owned(),
        };
    }
    if val_text.eq_ignore_ascii_case("on") {
        return RowControl::Toggle {
            on: true,
            is_default: false,
        };
    }
    if val_text.eq_ignore_ascii_case("off") {
        return RowControl::Toggle {
            on: false,
            is_default: false,
        };
    }
    if val_text.eq_ignore_ascii_case("default (on)") {
        return RowControl::Toggle {
            on: true,
            is_default: true,
        };
    }
    if val_text.eq_ignore_ascii_case("default (off)") {
        return RowControl::Toggle {
            on: false,
            is_default: true,
        };
    }
    RowControl::Choice {
        value: val_text.to_owned(),
    }
}

fn parse_hints(raw: &str) -> Vec<HintItem> {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("mouse1") || lower.contains("delete clear") {
        return vec![
            HintItem { key: "KEY/BTN".into(), action: "Bind".into() },
            HintItem { key: "DEL".into(), action: "Clear".into() },
            HintItem { key: "ESC".into(), action: "Cancel".into() },
        ];
    }
    if lower.contains("down reset") {
        return vec![
            HintItem { key: "L/R".into(), action: "Adjust".into() },
            HintItem { key: "DN".into(), action: "Reset".into() },
            HintItem { key: "ENTER".into(), action: "Save".into() },
            HintItem { key: "ESC".into(), action: "Cancel".into() },
        ];
    }
    if lower.contains("preview") && lower.contains("cancel") {
        return vec![
            HintItem { key: "L/R".into(), action: "Preview".into() },
            HintItem { key: "ENTER".into(), action: "Keep".into() },
            HintItem { key: "ESC".into(), action: "Cancel".into() },
        ];
    }
    if lower.contains("choose") && lower.contains("cancel") {
        return vec![
            HintItem { key: "L/R".into(), action: "Choose".into() },
            HintItem { key: "ENTER".into(), action: "Apply".into() },
            HintItem { key: "ESC".into(), action: "Cancel".into() },
        ];
    }
    vec![
        HintItem { key: "UP/DN".into(), action: "Move".into() },
        HintItem { key: "L/R".into(), action: "Tab".into() },
        HintItem { key: "ENTER".into(), action: "Edit".into() },
        HintItem { key: "ESC".into(), action: "Close".into() },
        HintItem { key: "F10".into(), action: "Hide".into() },
    ]
}

// ============================================================================
// Exact Layout Geometry & Hit-Testing (Left-Docked Vertical-Rail Command Deck)
// ============================================================================

/// Exact slider pixel bounds in canvas-local coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SliderHitBox {
    pub(crate) row_index: usize,
    pub(crate) row_rect: Rect,
    pub(crate) track_rect: Rect,
    pub(crate) reset_rect: Rect,
    pub(crate) start_col: f32,
    pub(crate) end_col: f32,
    pub(crate) reset_col: f32,
}

/// Interactive hit target inside the VCRR Command Deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HitTarget {
    Tab(usize),
    Row(usize),
    Toggle(usize),
    SliderTrack(usize),
    SliderReset(usize),
}

/// Computed pixel layout of the left-docked VCRR Command Deck.
#[derive(Debug, Clone, Default)]
pub(crate) struct MenuLayout {
    pub(crate) scale: f32,
    pub(crate) canvas_w: u32,
    pub(crate) canvas_h: u32,
    /// Top-left of the canvas in output-frame pixels (left-docked).
    pub(crate) origin_x: f32,
    pub(crate) origin_y: f32,
    pub(crate) shell: Rect,
    /// Left vertical navigation & telemetry rail.
    pub(crate) rail: Rect,
    pub(crate) rail_brand: Rect,
    pub(crate) rail_telemetry: Rect,
    /// Right workspace column (header, list, inspector, footer).
    pub(crate) workspace: Rect,
    pub(crate) header: Rect,
    pub(crate) list_area: Rect,
    pub(crate) inspector: Rect,
    pub(crate) footer: Rect,
    pub(crate) tab_rects: smallvec::SmallVec<[Rect; 16]>,
    pub(crate) row_rects: smallvec::SmallVec<[Rect; 16]>,
    pub(crate) toggle_rects: smallvec::SmallVec<[Option<Rect>; 16]>,
    pub(crate) sliders: smallvec::SmallVec<[SliderHitBox; 16]>,
}

impl MenuLayout {
    /// Computes responsive left-docked layout for `(out_w, out_h)`.
    /// Returns `None` only for impossibly tiny outputs (< 640x360).
    pub(crate) fn compute(model: &MenuModel, out_w: u32, out_h: u32) -> Option<Self> {
        if out_w < 640 || out_h < 360 {
            return None;
        }
        let natural = (out_h as f32 / 1080.0).min(out_w as f32 / 1600.0);
        let max_fit_w = (out_w as f32 * 0.92) / (SHELL_W + 2.0 * SHADOW_PAD);
        let max_fit_h = (out_h as f32 * 0.94) / (SHELL_H + 2.0 * SHADOW_PAD);
        let min_fit = max_fit_w.min(max_fit_h);
        let scale = if natural > min_fit {
            min_fit
        } else {
            natural.max(min_fit.min(0.88))
        }
        .clamp(0.48, 2.25);

        let pad = (SHADOW_PAD * scale).round();
        let sw = (SHELL_W * scale).round();
        let sh = (SHELL_H * scale).round();
        let canvas_w = ((sw + 2.0 * pad).round() as u32).min(out_w);
        let canvas_h = ((sh + 2.0 * pad).round() as u32).min(out_h);

        // Left-docked so players can clearly see live visual changes in the center & right.
        let left_gap = ((LEFT_MARGIN * scale).round() as u32).min(out_w.saturating_sub(canvas_w));
        let origin_x = left_gap as f32;
        let origin_y = ((out_h.saturating_sub(canvas_h)) / 2) as f32;

        let s = |v: f32| v * scale;
        let shell = Rect::new(pad, pad, sw, sh);

        // Left Vertical Rail.
        let rail_w = s(RAIL_W).round();
        let rail = Rect::new(shell.x, shell.y, rail_w, shell.h);
        let rail_brand = Rect::new(rail.x, rail.y, rail.w, s(68.0));
        let rail_telemetry_h = s(224.0);
        let rail_telemetry = Rect::new(
            rail.x,
            rail.bottom() - rail_telemetry_h,
            rail.w,
            rail_telemetry_h,
        );

        // Stacked vertical category tabs inside the middle band of the left rail.
        let nav_top = rail_brand.bottom() + s(12.0);
        let nav_bottom = rail_telemetry.y - s(12.0);
        let tab_count = model.tabs.len().max(1);
        let tab_gap = s(5.0);
        let avail_h = (nav_bottom - nav_top).max(s(120.0));
        let max_tab_h = ((avail_h - tab_gap * (tab_count.saturating_sub(1) as f32))
            / tab_count as f32)
            .max(s(24.0));
        let tab_h = s(38.0).min(max_tab_h);
        let mut tab_rects = smallvec::SmallVec::new();
        let mut ty = nav_top;
        for _ in 0..model.tabs.len() {
            tab_rects.push(Rect::new(rail.x + s(8.0), ty, rail.w - s(16.0), tab_h));
            ty += tab_h + tab_gap;
        }

        // Right Workspace Column.
        let workspace = Rect::new(rail.right(), shell.y, shell.w - rail.w, shell.h);
        let header_h = s(58.0);
        let header = Rect::new(workspace.x, workspace.y, workspace.w, header_h);
        let footer_h = s(34.0);
        let footer = Rect::new(workspace.x, workspace.bottom() - footer_h, workspace.w, footer_h);
        let inspector_h = s(92.0);
        let inspector = Rect::new(workspace.x, footer.y - inspector_h, workspace.w, inspector_h);
        let list_area = Rect::new(
            workspace.x,
            header.bottom(),
            workspace.w,
            (inspector.y - header.bottom()).max(s(180.0)),
        );

        // 14 flat setting rows inside `list_area`.
        let rows_top = list_area.y + s(6.0);
        let rows_bottom = list_area.bottom() - s(6.0);
        let slot_h = (rows_bottom - rows_top) / VISIBLE_ROWS as f32;
        let row_h = (slot_h - s(2.0)).max(s(18.0));
        let row_x = list_area.x + s(10.0);
        let row_w = list_area.w - s(24.0);

        let mut row_rects = smallvec::SmallVec::new();
        let mut toggle_rects = smallvec::SmallVec::new();
        let mut sliders = smallvec::SmallVec::new();

        for (i, row) in model.rows.iter().take(VISIBLE_ROWS).enumerate() {
            let ry = rows_top + i as f32 * slot_h + (slot_h - row_h) * 0.5;
            let r = Rect::new(row_x, ry, row_w, row_h);
            row_rects.push(r);

            // Control zone: 46% to 85% of row width; right 15% holds crisp timing tag.
            let ctrl_x0 = r.x + r.w * 0.46;
            let ctrl_x1 = r.x + r.w * 0.85;

            match &row.control {
                RowControl::Toggle { .. } => {
                    // Dual-segment rocker [ OFF | ON ].
                    let sw_w = s(76.0);
                    let sw_h = s(22.0).min(r.h - s(6.0));
                    let sw_rect = Rect::new(ctrl_x1 - sw_w, r.center_y() - sw_h * 0.5, sw_w, sw_h);
                    toggle_rects.push(Some(sw_rect));
                }
                RowControl::Slider {
                    start_col,
                    end_col,
                    reset_col,
                    ..
                } => {
                    toggle_rects.push(None);
                    let val_w = s(64.0);
                    let reset_w = s(38.0);
                    let reset_h = s(21.0).min(r.h - s(6.0));
                    let gap = s(8.0);
                    let track_x = ctrl_x0 + val_w + gap;
                    let reset_x = ctrl_x1 - reset_w;
                    let track_w = (reset_x - gap - track_x).max(s(44.0));
                    let track_h = s(4.0).max(3.0);
                    let track_rect = Rect::new(
                        track_x,
                        r.center_y() - track_h * 0.5,
                        track_w,
                        track_h,
                    );
                    let reset_rect = Rect::new(
                        reset_x,
                        r.center_y() - reset_h * 0.5,
                        reset_w,
                        reset_h,
                    );
                    sliders.push(SliderHitBox {
                        row_index: i,
                        row_rect: r,
                        track_rect,
                        reset_rect,
                        start_col: f32::from(*start_col),
                        end_col: f32::from(*end_col),
                        reset_col: f32::from(*reset_col),
                    });
                }
                _ => {
                    toggle_rects.push(None);
                }
            }
        }

        Some(Self {
            scale,
            canvas_w,
            canvas_h,
            origin_x,
            origin_y,
            shell,
            rail,
            rail_brand,
            rail_telemetry,
            workspace,
            header,
            list_area,
            inspector,
            footer,
            tab_rects,
            row_rects,
            toggle_rects,
            sliders,
        })
    }

    /// Converts normalized output cursor `[u, v]` in `[0, 1]` to canvas-local pixels.
    #[inline]
    pub(crate) fn cursor_to_local(&self, out_w: u32, out_h: u32, [u, v]: [f32; 2]) -> (f32, f32) {
        let px = u * out_w as f32;
        let py = v * out_h as f32;
        (px - self.origin_x, py - self.origin_y)
    }

    /// Hit-tests a normalized output cursor `[u, v]` against all interactive
    /// elements in the VCRR Command Deck.
    pub(crate) fn hit_test(&self, out_w: u32, out_h: u32, cursor: [f32; 2]) -> Option<HitTarget> {
        let (lx, ly) = self.cursor_to_local(out_w, out_h, cursor);
        if !self.shell.contains(lx, ly) {
            return None;
        }
        for (i, rect) in self.tab_rects.iter().enumerate() {
            if rect.contains(lx, ly) {
                return Some(HitTarget::Tab(i));
            }
        }
        for slider in &self.sliders {
            if slider.reset_rect.contains(lx, ly) {
                return Some(HitTarget::SliderReset(slider.row_index));
            }
            let hit_track = Rect::new(
                slider.track_rect.x - 8.0 * self.scale,
                slider.row_rect.y,
                slider.track_rect.w + 16.0 * self.scale,
                slider.row_rect.h,
            );
            if hit_track.contains(lx, ly) {
                return Some(HitTarget::SliderTrack(slider.row_index));
            }
        }
        for (i, rect) in self.row_rects.iter().enumerate() {
            if rect.contains(lx, ly) {
                if self.toggle_rects.get(i).and_then(|o| *o).is_some_and(|t| t.contains(lx, ly)) {
                    return Some(HitTarget::Toggle(i));
                }
                return Some(HitTarget::Row(i));
            }
        }
        None
    }

    /// Maps normalized output cursor `[u, v]` onto the grid column expected by
    /// `vcrr-pc::panels::vcrr::menu`.
    pub(crate) fn slider_column(
        &self,
        out_w: u32,
        out_h: u32,
        cursor: [f32; 2],
        dragging: bool,
    ) -> Option<f32> {
        let slider = self.sliders.first()?;
        let (lx, ly) = self.cursor_to_local(out_w, out_h, cursor);
        if !dragging && !(slider.row_rect.y..=slider.row_rect.bottom()).contains(&ly) {
            return None;
        }
        if !dragging && slider.reset_rect.contains(lx, ly) {
            return Some(slider.reset_col + 2.0);
        }
        let span = slider.track_rect.w.max(1.0);
        let t = (lx - slider.track_rect.x) / span;
        if !dragging {
            let pad_t = (8.0 * self.scale) / span;
            if t < -pad_t {
                return Some(slider.start_col - 4.0);
            }
            if t > 1.0 + pad_t {
                return Some(if lx < slider.reset_rect.x {
                    (slider.end_col + slider.reset_col) * 0.5
                } else {
                    slider.reset_col + 12.0
                });
            }
            let clamped = t.clamp(0.0, 1.0);
            return Some(slider.start_col + clamped * (slider.end_col - slider.start_col));
        }
        Some(slider.start_col + t * (slider.end_col - slider.start_col))
    }
}

// ============================================================================
// Original VCRR Command Deck Renderer
// ============================================================================

#[derive(Clone)]
struct BackdropCache {
    canvas_w: u32,
    canvas_h: u32,
    scale_bits: u32,
    canvas: Canvas,
}

static BACKDROP_CACHE: Mutex<Option<BackdropCache>> = Mutex::new(None);

/// Builds and caches the static two-zone architectural Command Deck backdrop.
fn backdrop_canvas(layout: &MenuLayout) -> Canvas {
    let scale_bits = layout.scale.to_bits();
    {
        let guard = BACKDROP_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cached) = guard.as_ref()
            && cached.canvas_w == layout.canvas_w
            && cached.canvas_h == layout.canvas_h
            && cached.scale_bits == scale_bits
        {
            return cached.canvas.clone();
        }
    }

    let mut c = Canvas::new(layout.canvas_w, layout.canvas_h);
    let s = layout.scale;
    let r = SHELL_RADIUS * s;

    // 1. Clean drop shadow behind the deck.
    c.drop_shadow_rounded_rect(layout.shell, r, 14.0 * s, 5.0 * s, [2, 5, 10], 0.56);

    // 2. Main midnight-slate workspace fill.
    c.fill_rounded_rect_grad_v(
        layout.shell,
        r,
        rgba([13, 20, 33], 240),
        rgba(SLATE_WORK, 242),
    );

    // 3. Deep obsidian left navigation rail (clipped to rail column).
    c.push_clip(layout.rail);
    c.fill_rounded_rect(layout.shell, r, rgba(OBSIDIAN_RAIL, 248));
    c.pop_clip();

    // 4. Recessed inspector & dark footer bands (respecting shell rounded corners).
    c.push_clip(layout.inspector);
    c.fill_rounded_rect(layout.shell, r, rgba(INSPECTOR_BG, 238));
    c.pop_clip();
    c.push_clip(layout.footer);
    c.fill_rounded_rect(layout.shell, r, rgba(FOOTER_BG, 246));
    c.pop_clip();

    // Subtle cool accent glow at top-left of rail brand header.
    c.fill_radial_glow(
        layout.rail.x + 28.0 * s,
        layout.rail.y + 22.0 * s,
        130.0 * s,
        70.0 * s,
        rgba(BABY_BLUE, 28),
        layout.shell,
        r,
    );

    // 5. Crisp architectural hairlines & vertical rail seam.
    let seam_w = (1.0 * s).max(1.0);
    c.fill_rounded_rect(
        Rect::new(layout.rail.right(), layout.shell.y + 1.0, seam_w, layout.shell.h - 2.0),
        0.0,
        rgba(BABY_BLUE, 50),
    );
    // Rail brand bottom hairline & telemetry top hairline.
    c.fill_hline(
        layout.rail.x + 12.0 * s,
        layout.rail_brand.bottom().round(),
        layout.rail.w - 24.0 * s,
        1.0,
        rgba(HAIRLINE_RGB, 190),
    );
    c.fill_hline(
        layout.rail.x + 12.0 * s,
        layout.rail_telemetry.y.round(),
        layout.rail.w - 24.0 * s,
        1.0,
        rgba(HAIRLINE_RGB, 190),
    );
    // Workspace header, inspector, and footer hairlines.
    c.fill_hline(
        layout.workspace.x + 1.0,
        layout.header.bottom().round(),
        layout.workspace.w - 2.0,
        1.0,
        rgba(HAIRLINE_RGB, 210),
    );
    c.fill_hline(
        layout.workspace.x + 1.0,
        layout.inspector.y.round(),
        layout.workspace.w - 2.0,
        1.0,
        rgba(BABY_BLUE, 52),
    );
    c.fill_hline(
        layout.workspace.x + 1.0,
        layout.footer.y.round(),
        layout.workspace.w - 2.0,
        1.0,
        rgba(HAIRLINE_RGB, 190),
    );

    // 6. Crisp outer deck border + top-left laser signature bar.
    c.stroke_rounded_rect(layout.shell, r, (1.1 * s).max(1.0), rgba(BABY_BLUE, 74));
    c.fill_rounded_rect_grad_h(
        Rect::new(layout.shell.x + r, layout.shell.y, layout.rail.w - r + 48.0 * s, (2.2 * s).max(2.0)),
        1.0 * s,
        rgba(BABY_BLUE_LIGHT, 245),
        rgba(BABY_BLUE_DEEP, 0),
    );

    let mut guard = BACKDROP_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(BackdropCache {
        canvas_w: layout.canvas_w,
        canvas_h: layout.canvas_h,
        scale_bits,
        canvas: c.clone(),
    });
    c
}

/// Paints the full VCRR F10 Command Deck into a premultiplied RGBA [`Canvas`].
pub(crate) fn render_menu(
    model: &MenuModel,
    out_w: u32,
    out_h: u32,
    theme: &GlassTheme,
) -> Option<(Canvas, MenuLayout)> {
    let layout = MenuLayout::compute(model, out_w, out_h)?;
    Some((paint_menu(model, &layout, theme), layout))
}

struct LiveMenu {
    source: Panel,
    size: (u32, u32),
    model: MenuModel,
    layout: MenuLayout,
}

fn render_live_menu(
    panel: &Panel,
    w: u32,
    h: u32,
    theme: &GlassTheme,
    telemetry: TelemetrySnapshot,
) -> Option<(Canvas, MenuLayout)> {
    thread_local! {
        static LAST: std::cell::RefCell<Option<LiveMenu>> = const { std::cell::RefCell::new(None) };
    }
    LAST.with_borrow_mut(|slot| {
        if let Some(last) = slot.as_mut().filter(|last| last.source == *panel) {
            if last.size != (w, h) {
                last.layout = MenuLayout::compute(&last.model, w, h)?;
                last.size = (w, h);
            }
            last.model.telemetry = telemetry;
        } else {
            let model = MenuModel::from_panel(panel, telemetry)?;
            let layout = MenuLayout::compute(&model, w, h)?;
            *slot = Some(LiveMenu { source: panel.clone(), size: (w, h), model, layout });
        }
        let last = slot.as_ref()?;
        Some((paint_menu(&last.model, &last.layout, theme), last.layout.clone()))
    })
}

fn paint_menu(model: &MenuModel, layout: &MenuLayout, _theme: &GlassTheme) -> Canvas {
    let mut c = backdrop_canvas(layout);

    // 1. Left Rail: brand mark, numbered vertical category nav, bottom live telemetry dock.
    paint_left_rail(&mut c, model, layout);

    // 2. Workspace Header: category title, subtitle, limiter tag, item index.
    paint_workspace_header(&mut c, model, layout);

    // 3. Workspace List: 14 flat setting rows with original VCRR controls.
    paint_settings_list(&mut c, model, layout);

    // 4. Bottom Inspector Strip: selected setting description, timing, and live status/warnings.
    paint_inspector_strip(&mut c, model, layout);

    // 5. Compact Keycap Footer.
    paint_footer(&mut c, model, layout);

    c
}

fn paint_left_rail(c: &mut Canvas, model: &MenuModel, layout: &MenuLayout) {
    let s = layout.scale;

    // --- Brand Mark (Top of Left Rail) ---
    let br = layout.rail_brand;
    let bar_h = 30.0 * s;
    let bar_x = br.x + 14.0 * s;
    let bar_y = br.center_y() - bar_h * 0.5;
    c.fill_rounded_rect_grad_v(
        Rect::new(bar_x, bar_y, 3.0 * s, bar_h),
        1.5 * s,
        rgba(BABY_BLUE_LIGHT, 255),
        rgba(BABY_BLUE_DEEP, 255),
    );
    let tx = bar_x + 11.0 * s;
    c.draw_text(
        tx,
        bar_y - 1.5 * s,
        FontStyle::Display,
        19.0 * s,
        rgba(TEXT_WHITE, 255),
        TextAlign::Left,
        "VCRR",
    );
    c.draw_text(
        tx,
        bar_y + 18.5 * s,
        FontStyle::UiSemi,
        10.5 * s,
        rgba(BABY_BLUE, 245),
        TextAlign::Left,
        "by sh4rron",
    );

    // --- Vertical Numbered Category Stack ---
    let idx_font = 9.5 * s;
    let tab_font = 11.5 * s;
    for (i, (name, &rect)) in model.tabs.iter().zip(&layout.tab_rects).enumerate() {
        let active = i == model.active_tab;
        let hovered = model.hovered_tab == Some(i) && !active;

        if active {
            c.fill_rounded_rect(rect, CTRL_RADIUS * s, rgba(BABY_BLUE, 30));
            c.stroke_rounded_rect(rect, CTRL_RADIUS * s, (1.0 * s).max(1.0), rgba(BABY_BLUE, 96));
            // Sharp left active rail indicator.
            let bar_r = Rect::new(rect.x, rect.y + 4.0 * s, 3.0 * s, rect.h - 8.0 * s);
            c.fill_rounded_rect(bar_r, 1.5 * s, rgba(BABY_BLUE_LIGHT, 255));
        } else if hovered {
            c.fill_rounded_rect(rect, CTRL_RADIUS * s, rgba(BABY_BLUE, 15));
        }

        let idx_str = draw_text!("{:02}", i + 1);
        let (_, ih) = Canvas::measure_text(FontStyle::Mono, idx_font, &idx_str);
        let idx_col = if active { BABY_BLUE_LIGHT } else { DIM_INDEX_RGB };
        c.draw_text(
            rect.x + 10.0 * s,
            rect.center_y() - ih * 0.5,
            FontStyle::Mono,
            idx_font,
            rgba(idx_col, 245),
            TextAlign::Left,
            &idx_str,
        );

        let name_col = if active {
            TEXT_WHITE
        } else if hovered {
            TEXT_ICE
        } else {
            TEXT_MUTED
        };
        let (_, nh) = Canvas::measure_text(FontStyle::UiBold, tab_font, name);
        let name_x = rect.x + 30.0 * s;
        let name_max_w = (rect.right() - name_x - if active { 14.0 * s } else { 6.0 * s }).max(20.0);
        c.draw_text_ellipsis(
            name_x,
            rect.center_y() - nh * 0.5,
            name_max_w,
            FontStyle::UiBold,
            tab_font,
            rgba(name_col, 255),
            name,
        );

        if active {
            c.draw_chevron(
                rect.right() - 8.0 * s,
                rect.center_y(),
                4.8 * s,
                true,
                1.4 * s,
                rgba(BABY_BLUE_LIGHT, 240),
            );
        }
    }

    // --- Bottom Live Telemetry Dock ---
    let td = layout.rail_telemetry;
    let px = td.x + 12.0 * s;
    let pw = td.w - 24.0 * s;
    let mut y = td.y + 12.0 * s;

    // Live FPS + Health Dot.
    let eff_fps = model.telemetry.fps.unwrap_or(60.0);
    let dot_rgb = if model.telemetry.fps.is_none() {
        TEXT_MUTED
    } else if eff_fps >= 58.0 {
        STATUS_GREEN
    } else if eff_fps >= 38.0 {
        STATUS_AMBER
    } else {
        STATUS_CORAL
    };
    c.fill_circle(px + 3.5 * s, y + 5.5 * s, 3.0 * s, rgba(dot_rgb, 255));
    c.draw_text(
        px + 11.0 * s,
        y,
        FontStyle::UiBold,
        9.5 * s,
        rgba(TEXT_MUTED, 240),
        TextAlign::Left,
        "TELEMETRY",
    );
    y += 15.0 * s;

    let fps_str = model
        .telemetry
        .fps
        .map_or_else(|| "--".to_owned(), |v| format!("{v:.0}"));
    let fps_font = 24.0 * s;
    let (fw, fh) = Canvas::measure_text(FontStyle::Numeric, fps_font, &fps_str);
    let (_, ref_fh) = Canvas::measure_text(FontStyle::Numeric, fps_font, "60");
    let baseline_h = fh.max(ref_fh);
    c.draw_text(
        px,
        y + (baseline_h - fh) * 0.5,
        FontStyle::Numeric,
        fps_font,
        rgba(TEXT_WHITE, 255),
        TextAlign::Left,
        &fps_str,
    );
    c.draw_text(
        px + fw + 4.0 * s,
        y + baseline_h - 12.5 * s,
        FontStyle::UiBold,
        9.5 * s,
        rgba(BABY_BLUE, 245),
        TextAlign::Left,
        "FPS",
    );
    if let Some(ms) = model.telemetry.frame_ms {
        let ms_str = draw_text!("{ms:.1} ms");
        c.draw_text(
            td.right() - 12.0 * s,
            y + baseline_h - 13.0 * s,
            FontStyle::Numeric,
            10.5 * s,
            rgba(TEXT_ICE, 235),
            TextAlign::Right,
            &ms_str,
        );
    }
    y += baseline_h + 10.0 * s;

    // VRAM usage bar (when known).
    if let (Some(used), Some(budget)) =
        (model.telemetry.vram_used_gb, model.telemetry.vram_budget_gb)
    {
        let ratio = if budget > 0.0 {
            (used / budget).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bar_rgb = if ratio >= 0.94 {
            STATUS_CORAL
        } else if ratio >= 0.80 {
            STATUS_AMBER
        } else {
            BABY_BLUE
        };
        c.draw_text(px, y, FontStyle::UiBold, 9.0 * s, rgba(TEXT_MUTED, 235), TextAlign::Left, "VRAM");
        let vram_val = draw_text!("{used:.1}/{budget:.1}G");
        c.draw_text(
            td.right() - 12.0 * s,
            y - 0.5 * s,
            FontStyle::Numeric,
            10.0 * s,
            rgba(if ratio >= 0.94 { STATUS_CORAL } else { TEXT_ICE }, 250),
            TextAlign::Right,
            &vram_val,
        );
        y += 14.0 * s;
        let bar_h = 4.0 * s;
        c.fill_rounded_rect(Rect::new(px, y, pw, bar_h), 2.0 * s, rgba(CARD_BG, 255));
        let fill_w = (pw * ratio).max(if ratio > 0.0 { 3.0 * s } else { 0.0 });
        c.fill_rounded_rect(Rect::new(px, y, fill_w, bar_h), 2.0 * s, rgba(bar_rgb, 255));
        y += 12.0 * s;
    }

    // GPU Load line (when known).
    if let Some(busy) = model.telemetry.gpu_busy {
        c.draw_text(px, y, FontStyle::UiBold, 9.0 * s, rgba(TEXT_MUTED, 235), TextAlign::Left, "GPU LOAD");
        let busy_str = draw_text!("{busy:.0}%");
        c.draw_text(
            td.right() - 12.0 * s,
            y - 0.5 * s,
            FontStyle::Numeric,
            10.0 * s,
            rgba(BABY_BLUE_LIGHT, 250),
            TextAlign::Right,
            &busy_str,
        );
        y += 17.0 * s;
    }

    // Compact pipeline status chips (max 3 stacked chips above version stamp).
    let version_y = td.bottom() - 22.0 * s;
    let chips: [Option<(&str, [u8; 3])>; 4] = [
        model.telemetry.output_label.as_deref().map(|v| (v, BABY_BLUE_LIGHT)),
        model.telemetry.fg_badge.as_deref().map(|v| (v, BABY_BLUE)),
        model.telemetry.upscaler_badge.as_deref().map(|v| (v, TEXT_ICE)),
        model.telemetry.rt_badge.as_deref().map(|v| (v, STATUS_GREEN)),
    ];
    let chip_h = 17.0 * s;
    for chip in chips.into_iter().flatten() {
        if y + chip_h > version_y - 4.0 * s {
            break;
        }
        let chip_r = Rect::new(px, y, pw, chip_h);
        c.fill_rounded_rect(chip_r, 3.0 * s, rgba(CARD_BG, 225));
        c.stroke_rounded_rect(chip_r, 3.0 * s, (0.9 * s).max(1.0), rgba(CTRL_BORDER, 180));
        let (_, ch) = Canvas::measure_text(FontStyle::Numeric, 9.8 * s, chip.0);
        c.draw_text_ellipsis(
            chip_r.x + 6.0 * s,
            chip_r.center_y() - ch * 0.5,
            chip_r.w - 12.0 * s,
            FontStyle::Numeric,
            9.8 * s,
            rgba(chip.1, 245),
            chip.0,
        );
        y += chip_h + 4.0 * s;
    }

    // Bottom version signature.
    let ver = draw_text!("VCRR v{}", env!("CARGO_PKG_VERSION"));
    c.draw_text(
        px,
        version_y + 2.0 * s,
        FontStyle::Mono,
        9.5 * s,
        rgba(DIM_INDEX_RGB, 230),
        TextAlign::Left,
        &ver,
    );
}

fn paint_workspace_header(c: &mut Canvas, model: &MenuModel, layout: &MenuLayout) {
    let s = layout.scale;
    let hd = layout.header;
    let pad_x = 16.0 * s;

    let active_name = model
        .tabs
        .get(model.active_tab)
        .map_or("SETTINGS", String::as_str);

    // Top row: Bold category title + right-aligned limiter badge & counter.
    let title_y = hd.y + 11.0 * s;
    c.draw_text(
        hd.x + pad_x,
        title_y,
        FontStyle::Display,
        16.0 * s,
        rgba(TEXT_WHITE, 255),
        TextAlign::Left,
        active_name,
    );

    // Right-aligned counter (`03 / 23`).
    let count_str = draw_text!("{:02} / {:02}", model.cursor_one_based, model.total_items.max(1));
    let (cw, ch) = Canvas::measure_text(FontStyle::Numeric, 11.5 * s, &count_str);
    let right_x = hd.right() - pad_x;
    c.draw_text(
        right_x,
        title_y + 2.0 * s,
        FontStyle::Numeric,
        11.5 * s,
        rgba(BABY_BLUE_LIGHT, 245),
        TextAlign::Right,
        &count_str,
    );

    // Compact limiter tag left of counter.
    let lim_tag = advisor_tag(&model.limiter_text);
    let lim_rgb = tone_rgb(model.limiter_tone);
    let (lw, lh) = Canvas::measure_text(FontStyle::UiBold, 9.5 * s, lim_tag);
    let chip_w = lw + 18.0 * s;
    let chip_h = (ch + 5.0 * s).max(17.0 * s);
    let chip_r = Rect::new(
        right_x - cw - 12.0 * s - chip_w,
        title_y + 1.0 * s,
        chip_w,
        chip_h,
    );
    c.fill_rounded_rect(chip_r, 3.0 * s, rgba(lim_rgb, 28));
    c.stroke_rounded_rect(chip_r, 3.0 * s, (0.9 * s).max(1.0), rgba(lim_rgb, 110));
    c.fill_circle(chip_r.x + 7.0 * s, chip_r.center_y(), 2.2 * s, rgba(lim_rgb, 255));
    c.draw_text(
        chip_r.x + 13.0 * s,
        chip_r.center_y() - lh * 0.5,
        FontStyle::UiBold,
        9.5 * s,
        rgba(blend(TEXT_WHITE, lim_rgb, 0.35), 250),
        TextAlign::Left,
        lim_tag,
    );

    // Bottom line: page subtitle.
    if !model.page_subtitle.is_empty() {
        c.draw_text_ellipsis(
            hd.x + pad_x,
            hd.y + 34.0 * s,
            (hd.w - 2.0 * pad_x).max(40.0),
            FontStyle::Ui,
            11.2 * s,
            rgba(TEXT_MUTED, 235),
            &model.page_subtitle,
        );
    }
}

fn paint_settings_list(c: &mut Canvas, model: &MenuModel, layout: &MenuLayout) {
    let s = layout.scale;
    let label_font = 13.2 * s;
    let val_font = 12.2 * s;
    let when_font = 9.5 * s;
    let mut slider_iter = layout.sliders.iter();

    for (i, (row, &rect)) in model.rows.iter().zip(&layout.row_rects).enumerate() {
        // Subtle hairline separator above non-selected rows.
        if i > 0 && !row.selected && !model.rows[i - 1].selected {
            c.fill_hline(
                rect.x + 8.0 * s,
                rect.y - 1.0 * s,
                rect.w - 16.0 * s,
                1.0,
                rgba(HAIRLINE_RGB, 120),
            );
        }

        if row.selected {
            c.fill_rounded_rect(rect, CTRL_RADIUS * s, rgba(ROW_SELECTED_BG, 235));
            c.stroke_rounded_rect(rect, CTRL_RADIUS * s, (1.0 * s).max(1.0), rgba(BABY_BLUE, 108));
            // Sharp solid baby-blue vertical indicator on the left edge.
            c.fill_rounded_rect(
                Rect::new(rect.x, rect.y + 3.0 * s, 3.0 * s, rect.h - 6.0 * s),
                1.5 * s,
                rgba(BABY_BLUE_LIGHT, 255),
            );
        } else if row.hovered {
            c.fill_rounded_rect(rect, CTRL_RADIUS * s, rgba(ROW_HOVER_BG, 180));
        }

        let label_x = rect.x + 12.0 * s;
        let ctrl_x0 = rect.x + rect.w * 0.46;
        let ctrl_x1 = rect.x + rect.w * 0.85;
        let label_max_w = (ctrl_x0 - label_x - 8.0 * s).max(24.0);
        let label_style = if row.selected { FontStyle::UiSemi } else { FontStyle::Ui };
        let label_rgb = if row.selected { TEXT_WHITE } else { TEXT_ICE };
        let (_, lh) = Canvas::measure_text(label_style, label_font, &row.label);
        c.draw_text_ellipsis(
            label_x,
            rect.center_y() - lh * 0.5,
            label_max_w,
            label_style,
            label_font,
            rgba(label_rgb, 255),
            &row.label,
        );

        // Original VCRR Control Widgets.
        match &row.control {
            RowControl::Toggle { on, is_default } => {
                if let Some(sw) = layout.toggle_rects.get(i).and_then(|o| *o) {
                    draw_vcrr_rocker(c, sw, *on, row.selected, s);
                    if *is_default {
                        let (_, dh) = Canvas::measure_text(FontStyle::Mono, 9.5 * s, "DEF");
                        c.draw_text(
                            sw.x - 6.0 * s,
                            rect.center_y() - dh * 0.5,
                            FontStyle::Mono,
                            9.5 * s,
                            rgba(DIM_INDEX_RGB, 230),
                            TextAlign::Right,
                            "DEF",
                        );
                    }
                }
            }
            RowControl::Slider {
                value_text,
                fraction,
                reset_enabled,
                ..
            } => {
                if let Some(sl) = slider_iter.next() {
                    // Numeric readout on left of slider bar.
                    let (_, vh) = Canvas::measure_text(FontStyle::Numeric, 11.5 * s, value_text);
                    c.draw_text(
                        sl.track_rect.x - 8.0 * s,
                        rect.center_y() - vh * 0.5,
                        FontStyle::Numeric,
                        11.5 * s,
                        rgba(if row.selected { BABY_BLUE_LIGHT } else { TEXT_ICE }, 255),
                        TextAlign::Right,
                        value_text,
                    );

                    // Sharp linear bar slider + crisp vertical rectangular thumb.
                    draw_vcrr_slider(c, sl.track_rect, *fraction, row.selected, s);

                    // Flat `RST` button.
                    let rr = sl.reset_rect;
                    c.fill_rounded_rect(
                        rr,
                        3.0 * s,
                        rgba(if *reset_enabled { KEYCAP_BG } else { CTRL_WELL_BG }, 235),
                    );
                    c.stroke_rounded_rect(
                        rr,
                        3.0 * s,
                        (0.9 * s).max(1.0),
                        rgba(if *reset_enabled { BABY_BLUE } else { CTRL_BORDER }, if *reset_enabled { 96 } else { 110 }),
                    );
                    let (_, rh) = Canvas::measure_text(FontStyle::Mono, 9.5 * s, "RST");
                    c.draw_text(
                        rr.x + rr.w * 0.5,
                        rr.center_y() - rh * 0.5,
                        FontStyle::Mono,
                        9.5 * s,
                        rgba(if *reset_enabled { TEXT_WHITE } else { DIM_INDEX_RGB }, 245),
                        TextAlign::Center,
                        "RST",
                    );
                }
            }
            RowControl::SegmentedEdit { value } => {
                let box_h = 23.0 * s;
                let max_w = (ctrl_x1 - ctrl_x0).max(74.0 * s);
                let (vw, vh) = Canvas::measure_text(FontStyle::UiSemi, val_font, value);
                let box_w = (vw + 42.0 * s).clamp(96.0 * s, max_w);
                let bx = Rect::new(ctrl_x1 - box_w, rect.center_y() - box_h * 0.5, box_w, box_h);
                c.fill_rounded_rect(bx, CTRL_RADIUS * s, rgba([24, 52, 84], 245));
                c.stroke_rounded_rect(bx, CTRL_RADIUS * s, (1.2 * s).max(1.0), rgba(BABY_BLUE_LIGHT, 235));
                c.draw_chevron(
                    bx.x + 11.0 * s,
                    bx.center_y(),
                    6.2 * s,
                    false,
                    1.5 * s,
                    rgba(BABY_BLUE_LIGHT, 255),
                );
                c.draw_chevron(
                    bx.right() - 11.0 * s,
                    bx.center_y(),
                    6.2 * s,
                    true,
                    1.5 * s,
                    rgba(BABY_BLUE_LIGHT, 255),
                );
                let inner_max = (bx.w - 34.0 * s).max(16.0);
                if vw <= inner_max {
                    c.draw_text(
                        bx.x + bx.w * 0.5,
                        bx.center_y() - vh * 0.5,
                        FontStyle::UiSemi,
                        val_font,
                        rgba(TEXT_WHITE, 255),
                        TextAlign::Center,
                        value,
                    );
                } else {
                    c.draw_text_ellipsis(
                        bx.x + 18.0 * s,
                        bx.center_y() - vh * 0.5,
                        inner_max,
                        FontStyle::UiSemi,
                        val_font,
                        rgba(TEXT_WHITE, 255),
                        value,
                    );
                }
            }
            RowControl::RebindListening { prompt } => {
                let box_h = 22.0 * s;
                let box_w = (ctrl_x1 - ctrl_x0).min(168.0 * s);
                let bx = Rect::new(ctrl_x1 - box_w, rect.center_y() - box_h * 0.5, box_w, box_h);
                c.fill_rounded_rect(bx, CTRL_RADIUS * s, rgba(STATUS_AMBER, 32));
                c.stroke_rounded_rect(bx, CTRL_RADIUS * s, (1.0 * s).max(1.0), rgba(STATUS_AMBER, 175));
                let (_, vh) = Canvas::measure_text(FontStyle::UiSemi, 11.2 * s, prompt);
                c.draw_text(
                    bx.x + bx.w * 0.5,
                    bx.center_y() - vh * 0.5,
                    FontStyle::UiSemi,
                    11.2 * s,
                    rgba(STATUS_AMBER, 255),
                    TextAlign::Center,
                    prompt,
                );
            }
            RowControl::EnvLocked { value } => {
                let box_h = 22.0 * s;
                let max_w = (ctrl_x1 - ctrl_x0).max(58.0 * s);
                let (vw, vh) = Canvas::measure_text(FontStyle::UiSemi, 11.8 * s, value);
                let box_w = (vw + 26.0 * s).clamp(58.0 * s, max_w);
                let bx = Rect::new(ctrl_x1 - box_w, rect.center_y() - box_h * 0.5, box_w, box_h);
                c.fill_rounded_rect(bx, CTRL_RADIUS * s, rgba(STATUS_AMBER, 24));
                c.stroke_rounded_rect(bx, CTRL_RADIUS * s, (1.0 * s).max(1.0), rgba(STATUS_AMBER, 128));
                c.fill_rounded_rect(
                    Rect::new(bx.x + 7.0 * s, bx.center_y() - 2.5 * s, 5.0 * s, 5.0 * s),
                    1.0 * s,
                    rgba(STATUS_AMBER, 255),
                );
                c.draw_text_ellipsis(
                    bx.x + 16.0 * s,
                    bx.center_y() - vh * 0.5,
                    (bx.w - 22.0 * s).max(10.0),
                    FontStyle::UiSemi,
                    11.8 * s,
                    rgba(STATUS_AMBER, 255),
                    value,
                );
            }
            RowControl::Choice { value } => {
                let box_h = 22.0 * s;
                let max_w = (ctrl_x1 - ctrl_x0).max(58.0 * s);
                let style = if row.selected { FontStyle::UiSemi } else { FontStyle::Ui };
                let (vw, vh) = Canvas::measure_text(style, val_font, value);
                let box_w = (vw + 20.0 * s).clamp(62.0 * s, max_w);
                let bx = Rect::new(ctrl_x1 - box_w, rect.center_y() - box_h * 0.5, box_w, box_h);
                c.fill_rounded_rect(
                    bx,
                    CTRL_RADIUS * s,
                    rgba(if row.selected { [21, 42, 68] } else { CTRL_WELL_BG }, 220),
                );
                c.stroke_rounded_rect(
                    bx,
                    CTRL_RADIUS * s,
                    (1.0 * s).max(1.0),
                    rgba(if row.selected { BABY_BLUE } else { CTRL_BORDER }, if row.selected { 145 } else { 150 }),
                );
                let val_rgb = if row.selected { TEXT_WHITE } else { TEXT_ICE };
                if vw <= bx.w - 14.0 * s {
                    c.draw_text(
                        bx.x + bx.w * 0.5,
                        bx.center_y() - vh * 0.5,
                        style,
                        val_font,
                        rgba(val_rgb, 255),
                        TextAlign::Center,
                        value,
                    );
                } else {
                    c.draw_text_ellipsis(
                        bx.x + 8.0 * s,
                        bx.center_y() - vh * 0.5,
                        (bx.w - 14.0 * s).max(10.0),
                        style,
                        val_font,
                        rgba(val_rgb, 255),
                        value,
                    );
                }
            }
        }

        // Right-aligned crisp timing micro-badge (`LIVE`, `RESET`, `BOOT`, `ENV`, `BIND`).
        if !row.when_text.is_empty() {
            let (short_when, badge_rgb) = compact_when(&row.when_text, row.when_tone);
            let (ww, wh) = Canvas::measure_text(FontStyle::UiBold, when_font, short_when);
            let badge_w = (ww + 10.0 * s).max(38.0 * s);
            let badge_h = 17.0 * s;
            let badge_r = Rect::new(
                rect.right() - 6.0 * s - badge_w,
                rect.center_y() - badge_h * 0.5,
                badge_w,
                badge_h,
            );
            c.fill_rounded_rect(badge_r, 3.0 * s, rgba(badge_rgb, if row.selected { 34 } else { 18 }));
            c.draw_text(
                badge_r.x + badge_r.w * 0.5,
                badge_r.center_y() - wh * 0.5,
                FontStyle::UiBold,
                when_font,
                rgba(if row.selected { badge_rgb } else { blend(badge_rgb, TEXT_MUTED, 0.30) }, 245),
                TextAlign::Center,
                short_when,
            );
        }
    }

    // Slim sharp scrollbar when total_items exceeds 14 visible rows.
    if model.total_items > VISIBLE_ROWS {
        let track_x = layout.list_area.right() - 7.5 * s;
        let track_y = layout.list_area.y + 8.0 * s;
        let track_h = layout.list_area.h - 16.0 * s;
        let track_w = 3.0 * s;
        c.fill_rounded_rect(
            Rect::new(track_x, track_y, track_w, track_h),
            1.5 * s,
            rgba(HAIRLINE_RGB, 180),
        );
        let visible_frac = (VISIBLE_ROWS as f32 / model.total_items as f32).clamp(0.14, 1.0);
        let thumb_h = (track_h * visible_frac).max(22.0 * s);
        let max_scroll = model.total_items.saturating_sub(VISIBLE_ROWS).max(1) as f32;
        let pos_frac = (model.scroll_top as f32 / max_scroll).clamp(0.0, 1.0);
        let thumb_y = track_y + (track_h - thumb_h) * pos_frac;
        c.fill_rounded_rect(
            Rect::new(track_x, thumb_y, track_w, thumb_h),
            1.5 * s,
            rgba(BABY_BLUE, 225),
        );
    }
}

/// Original VCRR dual-segment rocker switch `[ OFF | ON ]` (zero iOS pills).
fn draw_vcrr_rocker(c: &mut Canvas, rect: Rect, on: bool, selected: bool, s: f32) {
    let r = CTRL_RADIUS * s;
    c.fill_rounded_rect(rect, r, rgba(CTRL_WELL_BG, 242));
    c.stroke_rounded_rect(
        rect,
        r,
        (1.0 * s).max(1.0),
        rgba(if selected { BABY_BLUE } else { CTRL_BORDER }, if selected { 160 } else { 170 }),
    );
    let inset = 2.0 * s;
    let half_w = (rect.w - 2.0 * inset) * 0.5;
    let seg_h = rect.h - 2.0 * inset;
    let off_r = Rect::new(rect.x + inset, rect.y + inset, half_w, seg_h);
    let on_r = Rect::new(rect.x + inset + half_w, rect.y + inset, half_w, seg_h);
    let seg_rad = 2.5 * s;

    if on {
        c.fill_rounded_rect(on_r, seg_rad, rgba(BABY_BLUE, 255));
    } else {
        c.fill_rounded_rect(off_r, seg_rad, rgba(ROCKER_OFF_BG, 250));
    }

    let font = 9.5 * s;
    let (_, th) = Canvas::measure_text(FontStyle::UiBold, font, "ON");
    c.draw_text(
        off_r.x + off_r.w * 0.5,
        off_r.center_y() - th * 0.5,
        FontStyle::UiBold,
        font,
        rgba(if on { DIM_INDEX_RGB } else { TEXT_WHITE }, 255),
        TextAlign::Center,
        "OFF",
    );
    c.draw_text(
        on_r.x + on_r.w * 0.5,
        on_r.center_y() - th * 0.5,
        FontStyle::UiBold,
        font,
        rgba(if on { OBSIDIAN_RAIL } else { DIM_INDEX_RGB }, 255),
        TextAlign::Center,
        "ON",
    );
}

/// Original VCRR linear bar slider with sharp rectangular thumb.
fn draw_vcrr_slider(c: &mut Canvas, track: Rect, fraction: f32, selected: bool, s: f32) {
    let frac = fraction.clamp(0.0, 1.0);
    c.fill_rounded_rect(track, 2.0 * s, rgba(CARD_BG, 255));
    let fill_w = (track.w * frac).max(if frac > 0.0 { 2.0 * s } else { 0.0 });
    c.fill_rounded_rect(
        Rect::new(track.x, track.y, fill_w, track.h),
        2.0 * s,
        rgba(if selected { BABY_BLUE_LIGHT } else { BABY_BLUE }, 255),
    );
    let thumb_w = 5.0 * s;
    let thumb_h = 14.0 * s;
    let thumb_x = (track.x + track.w * frac - thumb_w * 0.5).clamp(track.x, track.right() - thumb_w);
    let thumb = Rect::new(thumb_x, track.center_y() - thumb_h * 0.5, thumb_w, thumb_h);
    c.fill_rounded_rect(thumb, 1.5 * s, rgba(TEXT_WHITE, 255));
    c.stroke_rounded_rect(thumb, 1.5 * s, (0.9 * s).max(1.0), rgba(BABY_BLUE, 220));
}

fn paint_inspector_strip(c: &mut Canvas, model: &MenuModel, layout: &MenuLayout) {
    let s = layout.scale;
    let ins = layout.inspector;
    let Some(sel) = model.selected_row() else { return };

    let (_, restart_warn) = status_heading(&model.status_note);
    let accent = if restart_warn {
        STATUS_AMBER
    } else if !sel.when_text.is_empty() {
        compact_when(&sel.when_text, sel.when_tone).1
    } else {
        BABY_BLUE
    };

    // Left vertical status rule.
    c.fill_rounded_rect(
        Rect::new(ins.x + 12.0 * s, ins.y + 10.0 * s, 3.0 * s, ins.h - 20.0 * s),
        1.5 * s,
        rgba(accent, 235),
    );

    let pad_x = 24.0 * s;
    let right_x = ins.right() - 14.0 * s;
    let content_w = (right_x - (ins.x + pad_x)).max(60.0);

    // Top row: Selected option name + human-readable apply timing.
    let title_y = ins.y + 10.0 * s;
    c.draw_text_ellipsis(
        ins.x + pad_x,
        title_y,
        content_w * 0.66,
        FontStyle::UiBold,
        11.2 * s,
        rgba(BABY_BLUE_LIGHT, 255),
        &sel.label,
    );

    let timing_label = if restart_warn {
        "RESTART REQUIRED"
    } else if !sel.when_text.is_empty() {
        match compact_when(&sel.when_text, sel.when_tone).0 {
            "LIVE" => "APPLIES LIVE",
            "RESET" => "FRAME RESET",
            "BOOT" => "NEXT LAUNCH",
            "ENV" => "ENV LOCKED",
            "BIND" => "KEY REBIND",
            other => other,
        }
    } else {
        ""
    };
    if !timing_label.is_empty() {
        c.draw_text(
            right_x,
            title_y,
            FontStyle::UiBold,
            9.8 * s,
            rgba(accent, 245),
            TextAlign::Right,
            timing_label,
        );
    }

    // Body copy: 2 wrapped lines of setting description.
    let body = if !model.selected_about.is_empty() {
        model.selected_about.as_str()
    } else if !model.selected_effect.is_empty() {
        model.selected_effect.as_str()
    } else {
        "Adjust with Enter or Left/Right. Changes save to settings.ini."
    };
    let has_status = !model.status_note.trim().is_empty();
    let max_body_lines = if has_status { 2 } else { 3 };
    let body_font = 11.2 * s;
    let line_h = 15.5 * s;
    let mut y = ins.y + 28.0 * s;
    for line in Canvas::wrap_text(FontStyle::Ui, body_font, body, content_w, max_body_lines) {
        c.draw_text(
            ins.x + pad_x,
            y,
            FontStyle::Ui,
            body_font,
            rgba(TEXT_ICE, 240),
            TextAlign::Left,
            &line,
        );
        y += line_h;
    }

    // Bottom single-line live status or restart notice (when present).
    if has_status {
        let note_rgb = if restart_warn {
            STATUS_AMBER
        } else {
            tone_rgb(model.status_tone)
        };
        let status_y = (ins.bottom() - 21.0 * s).max(y + 1.0 * s);
        if restart_warn {
            c.fill_rounded_rect(
                Rect::new(ins.x + pad_x - 4.0 * s, status_y - 2.0 * s, content_w + 8.0 * s, 17.0 * s),
                3.0 * s,
                rgba(STATUS_AMBER, 32),
            );
        }
        c.draw_text_ellipsis(
            ins.x + pad_x,
            status_y,
            content_w,
            FontStyle::UiSemi,
            10.8 * s,
            rgba(note_rgb, 250),
            model.status_note.trim(),
        );
    }
}

fn paint_footer(c: &mut Canvas, model: &MenuModel, layout: &MenuLayout) {
    let s = layout.scale;
    let foot = layout.footer;
    let cy = foot.center_y();
    let mut x = foot.x + 14.0 * s;
    let limit = foot.right() - 12.0 * s;

    let key_font = 9.5 * s;
    let act_font = 11.0 * s;
    let cap_h = 19.0 * s;

    for hint in &model.hints {
        let (kw, kh) = Canvas::measure_text(FontStyle::Mono, key_font, &hint.key);
        let (aw, ah) = Canvas::measure_text(FontStyle::Ui, act_font, &hint.action);
        let cap_w = kw + 10.0 * s;
        let item_w = cap_w + 5.0 * s + aw;
        if x + item_w > limit {
            break;
        }
        let cap = Rect::new(x, cy - cap_h * 0.5, cap_w, cap_h);
        c.fill_rounded_rect(cap, 3.0 * s, rgba(KEYCAP_BG, 240));
        c.stroke_rounded_rect(cap, 3.0 * s, (0.9 * s).max(1.0), rgba(CTRL_BORDER, 185));
        c.draw_text(
            cap.x + cap.w * 0.5,
            cap.center_y() - kh * 0.5,
            FontStyle::Mono,
            key_font,
            rgba(BABY_BLUE_LIGHT, 250),
            TextAlign::Center,
            &hint.key,
        );
        c.draw_text(
            cap.right() + 5.0 * s,
            cy - ah * 0.5,
            FontStyle::Ui,
            act_font,
            rgba(TEXT_MUTED, 245),
            TextAlign::Left,
            &hint.action,
        );
        x += item_w + 13.0 * s;
    }
}

/// Frame generation badge helper.
fn fg_badge(xess: Option<String>, extra: u32, name: &str) -> Option<String> {
    xess.or_else(|| (extra > 0).then(|| format!("{name} FG {}x", extra + 1)))
}

const RESTART_PREFIX: &str = "restart required";

fn status_heading(note: &str) -> (&'static str, bool) {
    let note = note.trim();
    if note.is_empty() {
        ("SESSION SNAPSHOT", false)
    } else if note
        .get(..RESTART_PREFIX.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(RESTART_PREFIX))
    {
        ("RESTART REQUIRED", true)
    } else {
        ("ENGINE & STATUS", false)
    }
}

fn compact_when(raw: &str, tone: Tone) -> (&str, [u8; 3]) {
    match raw.trim().to_ascii_lowercase().as_str() {
        "now" => ("LIVE", STATUS_GREEN),
        "now, resets" => ("RESET", BABY_BLUE),
        "next start" => ("BOOT", STATUS_AMBER),
        "environment" => ("ENV", STATUS_AMBER),
        "rebind" => ("BIND", TEXT_MUTED),
        "listening" => ("WAIT", STATUS_AMBER),
        "active" => ("ACTIVE", STATUS_GREEN),
        "ready" => ("READY", STATUS_GREEN),
        "paused" => ("PAUSED", STATUS_AMBER),
        "inactive" => ("IDLE", STATUS_AMBER),
        "low vram" => ("VRAM", STATUS_CORAL),
        "off" => ("OFF", TEXT_MUTED),
        _ => (raw.trim(), tone_rgb(tone)),
    }
}

fn tone_rgb(t: Tone) -> [u8; 3] {
    match t {
        Tone::Heading => TEXT_WHITE,
        Tone::Text => TEXT_ICE,
        Tone::Dim => TEXT_MUTED,
        Tone::Value => BABY_BLUE,
        Tone::Fixed => STATUS_AMBER,
        Tone::Now => STATUS_GREEN,
        Tone::Later => STATUS_AMBER,
        Tone::Rgb(rgb) => rgb,
    }
}

fn advisor_tag(summary: &str) -> &'static str {
    let up = summary.to_ascii_uppercase();
    if up.contains("VRAM") {
        "VRAM FULL"
    } else if up.contains("SHARED GPU MEMORY") {
        "SHARED FULL"
    } else if up.contains("VIRTUAL MEMORY") {
        "LOW MEMORY"
    } else if up.contains("COMPILING") {
        "SHADERS"
    } else if up.contains("CAP") {
        "FPS CAP"
    } else if up.starts_with("GPU") {
        "GPU BOUND"
    } else if up.starts_with("CPU") {
        "CPU BOUND"
    } else if up.starts_with("NO PROBLEM") {
        "OK"
    } else {
        "LIVE"
    }
}

// ============================================================================
// Screenshot Toast Notification (Top-Centered VCRR Midnight & Baby-Blue)
// ============================================================================

const SCREENSHOT_TOAST_COLUMNS: u16 = 56;
const TOAST_W: f32 = 560.0;

fn is_screenshot_toast(panel: &Panel) -> bool {
    panel.columns == SCREENSHOT_TOAST_COLUMNS
        && matches!(&panel.rows[..], [header, body]
            if header.band == Band::Title && header.spans.len() == 2
            && header.spans[1].column == 48 && body.band == Band::Plain
            && body.spans.len() == 1)
}

struct ToastGuard(u64);

impl Drop for ToastGuard {
    fn drop(&mut self) {
        let slot = &super::SLOTS[Place::Middle as usize];
        let current = slot.panel.lock().unwrap_or_else(|e| e.into_inner());
        if current
            .as_ref()
            .is_some_and(|(number, _)| *number == self.0)
        {
            super::hide();
        }
        drop(current);
        let mut cached = TOAST_CARD.lock().unwrap_or_else(|e| e.into_inner());
        if cached.as_ref().is_some_and(|card| card.number == self.0) {
            *cached = None;
        }
    }
}

struct ToastCard {
    number: u64,
    panel: Panel,
    compact: Canvas,
    first_upload: Option<Canvas>,
}

static TOAST_CARD: Mutex<Option<ToastCard>> = Mutex::new(None);

impl Panel {
    fn screenshot(heading: &str, path: &str, badge: &str, hdr: bool) -> Self {
        Self {
            columns: SCREENSHOT_TOAST_COLUMNS,
            rows: vec![
                Row {
                    band: Band::Title,
                    spans: vec![
                        Span {
                            column: 0,
                            text: heading.into(),
                            tone: Tone::Heading,
                        },
                        Span {
                            column: 48,
                            text: badge.into(),
                            tone: if hdr { Tone::Later } else { Tone::Value },
                        },
                    ],
                },
                Row {
                    band: Band::Plain,
                    spans: vec![Span {
                        column: 0,
                        text: path.into(),
                        tone: Tone::Text,
                    }],
                },
            ],
        }
    }

    /// Shows a brief top-centered VCRR notification with the saved PNG path.
    pub fn try_show_screenshot(
        heading: &str,
        path: &str,
        badge: &str,
        hdr: bool,
    ) -> Option<impl Drop + use<>> {
        let panel = Self::screenshot(heading, path, badge, hdr);
        Self::try_show_toast(panel)
    }

    fn try_show_toast(panel: Panel) -> Option<impl Drop + use<>> {
        if super::menu_shown() {
            return None;
        }
        let slot = &super::SLOTS[Place::Middle as usize];
        let previous = slot
            .panel
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|(number, _)| *number);
        let height = crate::dlss::output_size()
            .map(|(_, h)| h)
            .or_else(|| crate::host::shown_dpi().map(|(_, h)| h))
            .filter(|h| (360..=16384).contains(h))
            .unwrap_or(1080);
        let scale = toast_scale(height);
        let compact = draw_screenshot(&panel, scale);
        let first_upload = (!super::legacy_menu_forced())
            .then(|| top_centered(compact.clone(), height, TOAST_W));
        let mut current = slot.panel.lock().unwrap_or_else(|e| e.into_inner());
        if super::menu_shown() || current.as_ref().map(|(n, _)| *n) != previous {
            return None;
        }
        let number = super::NUMBER.fetch_add(1, Ordering::Relaxed) + 1;
        *TOAST_CARD.lock().unwrap_or_else(|e| e.into_inner()) = Some(ToastCard {
            number,
            panel: panel.clone(),
            compact,
            first_upload,
        });
        *current = Some((number, panel));
        super::mark_shown(Place::Middle);
        Some(ToastGuard(number))
    }
}

fn draw_screenshot(panel: &Panel, s: f32) -> Canvas {
    let header = &panel.rows[0].spans;
    let badge = &header[1];
    let accent = if badge.tone == Tone::Later {
        STATUS_AMBER
    } else {
        BABY_BLUE
    };
    let mut canvas = Canvas::new((TOAST_W * s).round() as u32, (108.0 * s).ceil() as u32);
    let r = |x, y, w, h| Rect::new(x * s, y * s, w * s, h * s);
    let card = r(12.0, 10.0, 536.0, 84.0);
    let radius = SHELL_RADIUS * s;
    canvas.drop_shadow_rounded_rect(card, radius, 10.0 * s, 3.0 * s, [2, 5, 10], 0.52);
    canvas.fill_rounded_rect_grad_v(card, radius, rgba(SLATE_WORK, 240), rgba(OBSIDIAN_RAIL, 244));
    canvas.stroke_rounded_rect(card, radius, (1.1 * s).max(1.0), rgba(accent, 96));
    canvas.fill_rounded_rect(r(12.0, 18.0, 3.5, 68.0), 1.5 * s, rgba(accent, 255));

    // Camera glyph.
    let ink = rgba(blend(accent, TEXT_WHITE, 0.32), 255);
    canvas.fill_rounded_rect(r(32.0, 26.0, 52.0, 52.0), 6.0 * s, rgba(accent, 28));
    canvas.stroke_rounded_rect(r(32.0, 26.0, 52.0, 52.0), 6.0 * s, s, rgba(accent, 110));
    canvas.fill_rounded_rect(r(43.0, 44.0, 30.0, 20.0), 3.0 * s, ink);
    canvas.fill_rounded_rect(r(50.0, 40.0, 12.0, 6.0), 2.0 * s, ink);
    canvas.fill_circle(58.0 * s, 54.0 * s, 6.0 * s, rgba(OBSIDIAN_RAIL, 255));
    canvas.stroke_circle(58.0 * s, 54.0 * s, 6.0 * s, 1.5 * s, rgba(TEXT_WHITE, 220));
    canvas.fill_circle(58.0 * s, 54.0 * s, 2.5 * s, ink);

    canvas.draw_text_ellipsis(
        100.0 * s,
        28.0 * s,
        345.0 * s,
        FontStyle::UiBold,
        13.0 * s,
        ink,
        &header[0].text,
    );
    canvas.draw_text_ellipsis(
        100.0 * s,
        50.0 * s,
        345.0 * s,
        FontStyle::UiSemi,
        14.5 * s,
        rgba(TEXT_WHITE, 255),
        &panel.rows[1].spans[0].text,
    );
    let chip = r(462.0, 36.0, 68.0, 32.0);
    canvas.fill_rounded_rect(chip, 4.0 * s, rgba(accent, 34));
    canvas.stroke_rounded_rect(chip, 4.0 * s, (1.0 * s).max(1.0), rgba(accent, 120));
    let font = if badge.text.len() > 4 { 13.5 } else { 16.0 };
    let (_, h) = Canvas::measure_text(FontStyle::Numeric, font * s, &badge.text);
    canvas.draw_text(
        chip.x + chip.w * 0.5,
        chip.center_y() - h * 0.5,
        FontStyle::Numeric,
        font * s,
        rgba(TEXT_WHITE, 255),
        TextAlign::Center,
        &badge.text,
    );
    canvas
}

fn toast_scale(height: u32) -> f32 {
    (height as f32 / 1080.0).clamp(0.75, 1.75)
}

fn top_centered(mut card: Canvas, out_h: u32, card_w: f32) -> Canvas {
    let scale = card.width as f32 / card_w;
    card.height = out_h - 2 * (24.0 * scale).round() as u32;
    card.pixels
        .resize(card.width as usize * card.height as usize, [0; 4]);
    card
}

fn toast_canvas(
    panel: &Panel,
    out_w: u32,
    out_h: u32,
    blended: bool,
) -> Option<(Canvas, MenuLayout)> {
    if out_w < 640 || out_h < 360 {
        return None;
    }
    let scale = toast_scale(out_h).min(out_w as f32 / TOAST_W);
    let ready = TOAST_CARD
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_mut()
        .filter(|c| c.panel == *panel && c.compact.width == (TOAST_W * scale).round() as u32)
        .map(|c| {
            if blended && let Some(upload) = c.first_upload.take() {
                return upload;
            }
            c.compact.clone()
        });
    let mut canvas = ready.unwrap_or_else(|| draw_screenshot(panel, scale));
    if blended {
        canvas = top_centered(canvas, out_h, TOAST_W);
    }
    let layout = MenuLayout {
        scale,
        canvas_w: canvas.width,
        canvas_h: canvas.height,
        origin_x: ((out_w - canvas.width) / 2) as f32,
        origin_y: ((out_h - canvas.height) / 2) as f32,
        ..MenuLayout::default()
    };
    Some((canvas, layout))
}

/// Fast premultiplied RGBA render for hardware alpha-blended presentation.
pub(crate) fn paint_settings_panel_premul(
    panel: &Panel,
    out_w: u32,
    out_h: u32,
) -> Option<(u32, u32, Vec<[u8; 4]>, MenuLayout)> {
    if is_screenshot_toast(panel) {
        let (canvas, layout) = toast_canvas(panel, out_w, out_h, true)?;
        return Some((canvas.width, canvas.height, canvas.pixels, layout));
    }
    let theme = super::theme::glass_theme();
    let (canvas, layout) = render_live_menu(panel, out_w, out_h, theme, TelemetrySnapshot::capture_live())?;
    Some((canvas.width, canvas.height, canvas.pixels, layout))
}

/// Solid-RGB fallback render when D3D12 alpha-blend is unavailable.
#[allow(dead_code)]
pub(crate) fn paint_settings_panel_solid(
    panel: &Panel,
    out_w: u32,
    out_h: u32,
) -> Option<(u32, u32, Vec<[u8; 3]>, MenuLayout)> {
    if is_screenshot_toast(panel) {
        let (canvas, layout) = toast_canvas(panel, out_w, out_h, false)?;
        let rgb = canvas.composite_over_rgb(OBSIDIAN_RAIL);
        return Some((canvas.width, canvas.height, rgb, layout));
    }
    let theme = super::theme::glass_theme();
    let (canvas, layout) = render_live_menu(panel, out_w, out_h, theme, TelemetrySnapshot::capture_live())?;
    let rgb = canvas.composite_over_rgb(OBSIDIAN_RAIL);
    Some((canvas.width, canvas.height, rgb, layout))
}

// ============================================================================
// Standalone Interactive State Machine (Tests & Headless UI Harness)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum MenuAction {
    Up,
    Down,
    Left,
    Right,
    PrevTab,
    NextTab,
    Confirm,
    Back,
    ResetDefault,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub(crate) enum SettingControl {
    Toggle { value: bool, default: bool },
    Segmented { choices: Vec<String>, index: usize, default: usize },
    Slider {
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        default: f32,
        unit: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub(crate) struct MenuItem {
    pub(crate) label: String,
    pub(crate) about: String,
    pub(crate) effect: String,
    pub(crate) when_text: String,
    pub(crate) when_tone: Tone,
    pub(crate) control: SettingControl,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub(crate) struct MenuPage {
    pub(crate) name: String,
    pub(crate) subtitle: String,
    pub(crate) items: Vec<MenuItem>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct VCRRMenuState {
    open: bool,
    pub(crate) pages: Vec<MenuPage>,
    pub(crate) active_tab: usize,
    pub(crate) cursors: Vec<usize>,
    pub(crate) scroll_tops: Vec<usize>,
    pub(crate) editing: bool,
    pub(crate) hovered: Option<HitTarget>,
    pub(crate) dragging_slider: Option<usize>,
    pub(crate) telemetry: TelemetrySnapshot,
    pub(crate) limiter_text: String,
    pub(crate) limiter_tone: Tone,
    pub(crate) status_note: String,
    pub(crate) status_tone: Tone,
    generation: u64,
}

#[allow(dead_code)]
impl VCRRMenuState {
    pub(crate) fn new(pages: Vec<MenuPage>) -> Self {
        let n = pages.len();
        Self {
            open: false,
            pages,
            active_tab: 0,
            cursors: vec![0; n],
            scroll_tops: vec![0; n],
            editing: false,
            hovered: None,
            dragging_slider: None,
            telemetry: TelemetrySnapshot::default(),
            limiter_text: "measuring...".to_owned(),
            limiter_tone: Tone::Dim,
            status_note: String::new(),
            status_tone: Tone::Dim,
            generation: 0,
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn open(&mut self) {
        if !self.open {
            self.open = true;
            self.generation += 1;
        }
    }

    pub(crate) fn close(&mut self) {
        if self.open {
            self.open = false;
            self.editing = false;
            self.hovered = None;
            self.dragging_slider = None;
            self.generation += 1;
        }
    }

    pub(crate) fn current_cursor(&self) -> usize {
        self.cursors.get(self.active_tab).copied().unwrap_or(0)
    }

    pub(crate) fn paint_if_open(
        &self,
        out_w: u32,
        out_h: u32,
        theme: &GlassTheme,
    ) -> Option<(Canvas, MenuLayout)> {
        if !self.open {
            return None;
        }
        let model = self.to_model();
        render_menu(&model, out_w, out_h, theme)
    }

    pub(crate) fn handle_action(&mut self, action: MenuAction) -> bool {
        if !self.open || self.pages.is_empty() {
            return false;
        }
        let page_count = self.pages.len();
        let tab = self.active_tab.min(page_count - 1);
        let item_count = self.pages[tab].items.len();

        if self.editing {
            if item_count == 0 {
                self.editing = false;
                return true;
            }
            let cur = self.cursors[tab].min(item_count - 1);
            match action {
                MenuAction::Left => self.adjust_item(tab, cur, -1),
                MenuAction::Right => self.adjust_item(tab, cur, 1),
                MenuAction::ResetDefault => self.reset_item(tab, cur),
                MenuAction::Confirm | MenuAction::Back => self.editing = false,
                _ => return false,
            }
            self.generation += 1;
            return true;
        }

        match action {
            MenuAction::Up if item_count > 0 => {
                let c = &mut self.cursors[tab];
                *c = (*c + item_count - 1) % item_count;
                self.ensure_visible(tab);
            }
            MenuAction::Down if item_count > 0 => {
                let c = &mut self.cursors[tab];
                *c = (*c + 1) % item_count;
                self.ensure_visible(tab);
            }
            MenuAction::PrevTab | MenuAction::Left => {
                self.active_tab = (tab + page_count - 1) % page_count;
            }
            MenuAction::NextTab | MenuAction::Right => {
                self.active_tab = (tab + 1) % page_count;
            }
            MenuAction::Confirm if item_count > 0 => {
                let cur = self.cursors[tab].min(item_count - 1);
                if let SettingControl::Toggle { value, .. } = &mut self.pages[tab].items[cur].control {
                    *value = !*value;
                } else {
                    self.editing = true;
                }
            }
            MenuAction::ResetDefault if item_count > 0 => {
                let cur = self.cursors[tab].min(item_count - 1);
                self.reset_item(tab, cur);
            }
            MenuAction::Back => {
                self.close();
                return true;
            }
            _ => return false,
        }
        self.generation += 1;
        true
    }

    pub(crate) fn handle_pointer_move(
        &mut self,
        out_w: u32,
        out_h: u32,
        cursor: [f32; 2],
    ) -> Option<HitTarget> {
        if !self.open {
            return None;
        }
        let model = self.to_model();
        let layout = MenuLayout::compute(&model, out_w, out_h)?;
        if let Some(vis_idx) = self.dragging_slider {
            self.drag_slider_at(&layout, out_w, out_h, cursor, vis_idx);
            return Some(HitTarget::SliderTrack(vis_idx));
        }
        let hit = layout.hit_test(out_w, out_h, cursor);
        if self.hovered != hit {
            self.hovered = hit;
            self.generation += 1;
        }
        hit
    }

    pub(crate) fn handle_pointer_down(
        &mut self,
        out_w: u32,
        out_h: u32,
        cursor: [f32; 2],
    ) -> Option<HitTarget> {
        if !self.open {
            return None;
        }
        let model = self.to_model();
        let layout = MenuLayout::compute(&model, out_w, out_h)?;
        let hit = layout.hit_test(out_w, out_h, cursor)?;
        let tab = self.active_tab;
        let top = self.scroll_tops.get(tab).copied().unwrap_or(0);
        match hit {
            HitTarget::Tab(idx) => {
                if idx < self.pages.len() {
                    self.active_tab = idx;
                    self.editing = false;
                }
            }
            HitTarget::Toggle(vis_idx) => {
                let idx = top + vis_idx;
                if idx < self.pages[tab].items.len() {
                    self.cursors[tab] = idx;
                    self.editing = false;
                    if let SettingControl::Toggle { value, .. } = &mut self.pages[tab].items[idx].control {
                        *value = !*value;
                    }
                }
            }
            HitTarget::Row(vis_idx) => {
                let idx = top + vis_idx;
                if idx < self.pages[tab].items.len() {
                    let already = self.cursors[tab] == idx;
                    self.cursors[tab] = idx;
                    if already {
                        if let SettingControl::Toggle { value, .. } = &mut self.pages[tab].items[idx].control {
                            *value = !*value;
                        } else {
                            self.editing = !self.editing;
                        }
                    } else {
                        self.editing = false;
                    }
                }
            }
            HitTarget::SliderReset(vis_idx) => {
                let idx = top + vis_idx;
                if idx < self.pages[tab].items.len() {
                    self.cursors[tab] = idx;
                    self.reset_item(tab, idx);
                }
            }
            HitTarget::SliderTrack(vis_idx) => {
                let idx = top + vis_idx;
                if idx < self.pages[tab].items.len() {
                    self.cursors[tab] = idx;
                    self.dragging_slider = Some(vis_idx);
                    self.drag_slider_at(&layout, out_w, out_h, cursor, vis_idx);
                }
            }
        }
        self.hovered = Some(hit);
        self.generation += 1;
        Some(hit)
    }

    pub(crate) fn handle_pointer_up(&mut self) {
        if self.dragging_slider.take().is_some() {
            self.generation += 1;
        }
    }

    fn drag_slider_at(
        &mut self,
        layout: &MenuLayout,
        out_w: u32,
        out_h: u32,
        cursor: [f32; 2],
        vis_idx: usize,
    ) {
        let Some(sl) = layout.sliders.iter().find(|s| s.row_index == vis_idx) else {
            return;
        };
        let (lx, _) = layout.cursor_to_local(out_w, out_h, cursor);
        let frac = ((lx - sl.track_rect.x) / sl.track_rect.w.max(1.0)).clamp(0.0, 1.0);
        let tab = self.active_tab;
        let idx = self.scroll_tops.get(tab).copied().unwrap_or(0) + vis_idx;
        if let Some(item) = self.pages.get_mut(tab).and_then(|p| p.items.get_mut(idx))
            && let SettingControl::Slider { value, min, max, step, .. } = &mut item.control
        {
            let raw = *min + frac * (*max - *min);
            let snapped = if *step > 0.0 {
                (*min + ((raw - *min) / *step).round() * *step).clamp(*min, *max)
            } else {
                raw.clamp(*min, *max)
            };
            if (*value - snapped).abs() > 1e-4 {
                *value = snapped;
                self.generation += 1;
            }
        }
    }

    fn adjust_item(&mut self, tab: usize, cur: usize, delta: i32) {
        match &mut self.pages[tab].items[cur].control {
            SettingControl::Toggle { value, .. } => *value = !*value,
            SettingControl::Segmented { choices, index, .. } if !choices.is_empty() => {
                let n = choices.len() as i32;
                *index = ((*index as i32 + delta).rem_euclid(n)) as usize;
            }
            SettingControl::Slider { value, min, max, step, .. } => {
                *value = (*value + *step * delta as f32).clamp(*min, *max);
            }
            _ => {}
        }
    }

    fn reset_item(&mut self, tab: usize, cur: usize) {
        match &mut self.pages[tab].items[cur].control {
            SettingControl::Toggle { value, default } => *value = *default,
            SettingControl::Segmented { index, default, .. } => *index = *default,
            SettingControl::Slider { value, default, .. } => *value = *default,
        }
    }

    fn ensure_visible(&mut self, tab: usize) {
        let at = self.cursors[tab];
        let top = &mut self.scroll_tops[tab];
        if at < *top {
            *top = at;
        } else if at >= *top + VISIBLE_ROWS {
            *top = at + 1 - VISIBLE_ROWS;
        }
    }

    pub(crate) fn to_model(&self) -> MenuModel {
        let tabs: Vec<String> = self.pages.iter().map(|p| p.name.clone()).collect();
        let tab = self.active_tab.min(self.pages.len().saturating_sub(1));
        let page = self.pages.get(tab);
        let top = self.scroll_tops.get(tab).copied().unwrap_or(0);
        let cursor = self.cursors.get(tab).copied().unwrap_or(0);
        let hovered_tab = match self.hovered {
            Some(HitTarget::Tab(t)) => Some(t),
            _ => None,
        };
        let hovered_row = match self.hovered {
            Some(
                HitTarget::Row(r)
                | HitTarget::Toggle(r)
                | HitTarget::SliderTrack(r)
                | HitTarget::SliderReset(r),
            ) => Some(r),
            _ => None,
        };

        let mut rows = Vec::new();
        let mut selected_about = String::new();
        let mut selected_effect = String::new();
        let mut effect_tone = Tone::Now;
        let mut total_items = 0usize;
        let mut page_subtitle = String::new();

        if let Some(page) = page {
            total_items = page.items.len();
            page_subtitle = page.subtitle.clone();
            if let Some(sel) = page.items.get(cursor) {
                selected_about = sel.about.clone();
                selected_effect = sel.effect.clone();
                effect_tone = sel.when_tone;
            }
            for (slot, item) in page.items.iter().skip(top).take(VISIBLE_ROWS).enumerate() {
                let selected = top + slot == cursor;
                let hovered = hovered_row == Some(slot);
                let control = match &item.control {
                    SettingControl::Toggle { value, default } => RowControl::Toggle {
                        on: *value,
                        is_default: *value == *default,
                    },
                    SettingControl::Segmented { choices, index, .. } => {
                        let text = choices
                            .get(*index)
                            .cloned()
                            .unwrap_or_else(|| "default".to_owned());
                        if selected && self.editing {
                            RowControl::SegmentedEdit { value: text }
                        } else {
                            RowControl::Choice { value: text }
                        }
                    }
                    SettingControl::Slider { value, min, max, default, unit, .. } => {
                        let frac = if *max > *min {
                            ((*value - *min) / (*max - *min)).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        let value_text = if unit.is_empty() {
                            format!("{value:.0}")
                        } else {
                            format!("{value:.0} {unit}")
                        };
                        RowControl::Slider {
                            value_text,
                            fraction: frac,
                            start_col: 34,
                            end_col: 57,
                            reset_col: 60,
                            reset_enabled: (*value - *default).abs() > 1e-3,
                            editing: selected && self.editing,
                        }
                    }
                };
                rows.push(MenuRowView {
                    label: item.label.clone(),
                    control,
                    when_text: item.when_text.clone(),
                    when_tone: item.when_tone,
                    selected,
                    hovered,
                });
            }
        }

        let hints = if self.editing {
            vec![
                HintItem { key: "L/R".into(), action: "Adjust".into() },
                HintItem { key: "ENTER".into(), action: "Apply".into() },
                HintItem { key: "ESC".into(), action: "Cancel".into() },
            ]
        } else {
            vec![
                HintItem { key: "UP/DN".into(), action: "Move".into() },
                HintItem { key: "L/R".into(), action: "Tab".into() },
                HintItem { key: "ENTER".into(), action: "Edit".into() },
                HintItem { key: "ESC".into(), action: "Close".into() },
                HintItem { key: "F10".into(), action: "Hide".into() },
            ]
        };

        MenuModel {
            tabs,
            active_tab: tab,
            hovered_tab,
            page_subtitle,
            cursor_one_based: if total_items == 0 { 0 } else { cursor + 1 },
            total_items,
            scroll_top: top,
            rows,
            selected_about,
            selected_effect,
            effect_tone,
            status_note: self.status_note.clone(),
            status_tone: self.status_tone,
            limiter_text: self.limiter_text.clone(),
            limiter_tone: self.limiter_tone,
            hints,
            telemetry: self.telemetry.clone(),
        }
    }
}

/// Pure-Rust PNG encoder (`zlib_rs` + CRC32) for test visual previews.
#[cfg(test)]
pub(crate) fn encode_png_rgb(width: u32, height: u32, rgb: &[[u8; 3]]) -> Vec<u8> {
    assert_eq!(rgb.len(), (width * height) as usize);
    let mut raw = Vec::with_capacity((height as usize) * (1 + width as usize * 3));
    for y in 0..height as usize {
        raw.push(0u8);
        for &[r, g, b] in &rgb[y * width as usize..(y + 1) * width as usize] {
            raw.extend_from_slice(&[r, g, b]);
        }
    }
    let mut compressed = vec![0u8; raw.len() + raw.len() / 16 + 128];
    let config = zlib_rs::DeflateConfig::new(6);
    let (out_slice, rc) = zlib_rs::compress_slice(&mut compressed, &raw, config);
    assert_eq!(rc, zlib_rs::ReturnCode::Ok, "zlib compress failed: {rc:?}");
    let idat = out_slice.to_vec();

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in bytes {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }
    fn push_chunk(dst: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
        dst.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = dst.len();
        dst.extend_from_slice(&kind);
        dst.extend_from_slice(data);
        let crc = crc32(&dst[start..]);
        dst.extend_from_slice(&crc.to_be_bytes());
    }

    let mut png = Vec::with_capacity(idat.len() + 128);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 2;
    push_chunk(&mut png, *b"IHDR", &ihdr);
    push_chunk(&mut png, *b"IDAT", &idat);
    push_chunk(&mut png, *b"IEND", &[]);
    png
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::theme::OverlayPalette;
    use crate::overlay::{Row, Span};

    fn sample_panel_rt_fixes_page() -> Panel {
        let span = |column: u16, text: &str, tone: Tone| Span {
            column,
            text: text.to_owned(),
            tone,
        };
        let row = |band: Band, spans: Vec<Span>| Row { band, spans };
        Panel {
            columns: 76,
            rows: vec![
                row(
                    Band::Title,
                    vec![
                        span(1, "Settings", Tone::Heading),
                        span(12, " Display ", Tone::Dim),
                        span(22, "[RT & Fixes]", Tone::Value),
                        span(35, " HDR & FX ", Tone::Dim),
                        span(46, " Quality ", Tone::Dim),
                        span(56, " Controls ", Tone::Dim),
                        span(67, " System ", Tone::Dim),
                    ],
                ),
                row(
                    Band::Plain,
                    vec![
                        span(1, "Limiter:", Tone::Dim),
                        span(
                            10,
                            "GPU (96% busy) - enable Frame Gen or lower DLSS mode",
                            Tone::Value,
                        ),
                    ],
                ),
                row(
                    Band::Plain,
                    vec![
                        span(1, "Shadow fixes, ray tracing, denoiser, rain, fog, and DLSS 5.", Tone::Dim),
                        span(66, "3/24", Tone::Dim),
                    ],
                ),
                row(Band::Rule, vec![]),
                row(
                    Band::Plain,
                    vec![
                        span(2, "Night & Sun Shadow Fix", Tone::Text),
                        span(34, "on", Tone::Value),
                        span(60, "next start", Tone::Later),
                    ],
                ),
                row(
                    Band::Plain,
                    vec![
                        span(2, "Experimental RT (Q2+/Q3)", Tone::Text),
                        span(34, "default (off)", Tone::Value),
                        span(60, "next start", Tone::Later),
                    ],
                ),
                row(
                    Band::Selected,
                    vec![
                        span(2, "RT Ultra Denoiser", Tone::Heading),
                        span(34, "< crisp >", Tone::Value),
                        span(60, "next start", Tone::Later),
                    ],
                ),
                row(
                    Band::Plain,
                    vec![
                        span(2, "Rain Fix override (F10)", Tone::Text),
                        span(34, "on", Tone::Value),
                        span(60, "now", Tone::Now),
                    ],
                ),
                row(
                    Band::Plain,
                    vec![
                        span(2, "Smooth Fog Filter", Tone::Text),
                        span(34, "on", Tone::Value),
                        span(60, "now", Tone::Now),
                    ],
                ),
                row(
                    Band::Plain,
                    vec![
                        span(2, "Ray Reconstruction", Tone::Text),
                        span(34, "force on", Tone::Value),
                        span(60, "now", Tone::Now),
                    ],
                ),
                row(
                    Band::Plain,
                    vec![
                        span(2, "RR Preset", Tone::Text),
                        span(34, "default (auto)", Tone::Value),
                        span(60, "now", Tone::Now),
                    ],
                ),
                row(
                    Band::Plain,
                    vec![
                        span(2, "Max Ray Tracing", Tone::Text),
                        span(34, "default (off)", Tone::Value),
                        span(60, "off", Tone::Dim),
                    ],
                ),
                row(
                    Band::Plain,
                    vec![
                        span(2, "Path Tracing", Tone::Text),
                        span(34, "Off", Tone::Value),
                        span(60, "now, resets", Tone::Now),
                    ],
                ),
                row(
                    Band::Slider {
                        selected: false,
                        start: 34,
                        end: 57,
                        mark: 41_000,
                    },
                    vec![
                        span(2, "First-person FOV", Tone::Text),
                        span(21, "96 deg", Tone::Value),
                        span(60, "[Reset]", Tone::Text),
                        span(70, "now", Tone::Now),
                    ],
                ),
                row(
                    Band::Plain,
                    vec![
                        span(2, "Standalone RTAO", Tone::Text),
                        span(34, "Off", Tone::Value),
                        span(60, "now, resets", Tone::Now),
                    ],
                ),
                row(
                    Band::Plain,
                    vec![
                        span(2, "Full-detail reflections", Tone::Text),
                        span(34, "default (off)", Tone::Value),
                        span(60, "next start", Tone::Later),
                    ],
                ),
                row(
                    Band::Plain,
                    vec![
                        span(2, "Reflection quality", Tone::Text),
                        span(34, "ultra", Tone::Fixed),
                        span(60, "environment", Tone::Fixed),
                    ],
                ),
                row(
                    Band::Plain,
                    vec![
                        span(2, "Sharper textures", Tone::Text),
                        span(34, "off", Tone::Value),
                        span(60, "now", Tone::Now),
                    ],
                ),
                row(Band::Rule, vec![]),
                row(
                    Band::Plain,
                    vec![span(
                        1,
                        "Ray-traced reflection and GI denoiser tuning preset (auto, crisp, max, raw, or off).",
                        Tone::Text,
                    )],
                ),
                row(Band::Plain, vec![span(1, "", Tone::Text)]),
                row(
                    Band::Plain,
                    vec![span(
                        1,
                        "Takes effect at the next start (RT denoiser globals are applied at startup).",
                        Tone::Later,
                    )],
                ),
                row(Band::Plain, vec![span(1, "", Tone::Later)]),
                row(
                    Band::Plain,
                    vec![span(
                        1,
                        "Active: DLSS 4.0 Super Resolution (Preset K) + Ray Reconstruction.",
                        Tone::Later,
                    )],
                ),
                row(Band::Rule, vec![]),
                row(
                    Band::Plain,
                    vec![span(
                        1,
                        "Up/Down move   Left/Right page   A/Enter change   B/Esc close   F10 hide",
                        Tone::Dim,
                    )],
                ),
            ],
        }
    }

    fn sample_telemetry() -> TelemetrySnapshot {
        TelemetrySnapshot {
            fps: Some(39.2),
            frame_ms: Some(25.5),
            gpu_busy: Some(96.0),
            vram_used_gb: Some(6.0),
            vram_budget_gb: Some(6.8),
            output_label: Some("1080p -> 1440p".to_owned()),
            upscaler_badge: Some("DLSS K".to_owned()),
            fg_badge: Some("DLSS FG 2x".to_owned()),
            rt_badge: Some("RR ON".to_owned()),
            hdr_badge: None,
        }
    }

    fn sample_interactive_state() -> VCRRMenuState {
        let pages = vec![
            MenuPage {
                name: "Display".to_owned(),
                subtitle: "Display, upscaling, frame generation, and world density.".to_owned(),
                items: vec![
                    MenuItem {
                        label: "Frame-rate cap".to_owned(),
                        about: "Limits presented frames per second for consistent frame times.".to_owned(),
                        effect: "Takes effect immediately and saves to settings.ini.".to_owned(),
                        when_text: "now".to_owned(),
                        when_tone: Tone::Now,
                        control: SettingControl::Segmented {
                            choices: vec!["30 fps".into(), "40 fps".into(), "60 fps".into(), "uncapped".into()],
                            index: 2,
                            default: 2,
                        },
                    },
                    MenuItem {
                        label: "Night & Sun Shadow Fix".to_owned(),
                        about: "Sharp 3072 sun CSM + 1024 night local-light shadow atlas.".to_owned(),
                        effect: "Takes effect at next launch.".to_owned(),
                        when_text: "next start".to_owned(),
                        when_tone: Tone::Later,
                        control: SettingControl::Toggle { value: true, default: false },
                    },
                    MenuItem {
                        label: "First-person FOV".to_owned(),
                        about: "Horizontal field of view in degrees at 16:9.".to_owned(),
                        effect: "Previews live and saves on confirm.".to_owned(),
                        when_text: "now".to_owned(),
                        when_tone: Tone::Now,
                        control: SettingControl::Slider {
                            value: 95.0,
                            min: 65.0,
                            max: 120.0,
                            step: 1.0,
                            default: 80.0,
                            unit: "deg".to_owned(),
                        },
                    },
                ],
            },
            MenuPage {
                name: "RT & Fixes".to_owned(),
                subtitle: "Shadow fixes, ray tracing, denoiser, rain, fog, and DLSS 5.".to_owned(),
                items: vec![MenuItem {
                    label: "RT Ultra Denoiser".to_owned(),
                    about: "Ray-traced reflection and GI denoiser tuning preset.".to_owned(),
                    effect: "Takes effect at next start.".to_owned(),
                    when_text: "next start".to_owned(),
                    when_tone: Tone::Later,
                    control: SettingControl::Segmented {
                        choices: vec!["off".into(), "auto".into(), "crisp".into(), "max".into()],
                        index: 2,
                        default: 0,
                    },
                }],
            },
        ];
        let mut st = VCRRMenuState::new(pages);
        st.telemetry = sample_telemetry();
        st.limiter_text = "GPU (96% busy) - enable Frame Gen or lower DLSS mode".to_owned();
        st.limiter_tone = Tone::Value;
        st
    }

    #[test]
    fn the_advisors_chip_names_a_problem_only_when_there_is_one() {
        use crate::overlay::advisor::{Diagnosis, GpuFix, Usage, VramFix};
        let usage = Usage { used: 16 << 30, budget: 15 << 30 };
        for (d, tag) in [
            (Diagnosis::Measuring, "LIVE"),
            (Diagnosis::Fine { busy: 78.0 }, "OK"),
            (Diagnosis::GpuBound { busy: 97.0, fix: GpuFix::Resolution }, "GPU BOUND"),
            (Diagnosis::CpuBound { busy: 40.0, frame_generation: true }, "CPU BOUND"),
            (Diagnosis::FrameCap { cap: 30 }, "FPS CAP"),
            (Diagnosis::FrameCap { cap: 60 }, "FPS CAP"),
            (Diagnosis::VramFull { usage, fix: VramFix::RayReconstruction }, "VRAM FULL"),
            (Diagnosis::LowMemory { left: 1 << 30, shared: false }, "LOW MEMORY"),
            (Diagnosis::LowMemory { left: 1 << 30, shared: true }, "SHARED FULL"),
            (Diagnosis::CompilingShaders { left: 42 }, "SHADERS"),
        ] {
            assert_eq!(advisor_tag(&d.summary()), tag, "{d:?}");
        }
    }

    #[test]
    fn the_frame_generation_pill_never_claims_xess_while_it_does_not_generate() {
        assert_eq!(fg_badge(Some("XeSS FG 2x".into()), 0, "DLSS"), Some("XeSS FG 2x".into()));
        assert_eq!(fg_badge(Some("XeSS FG waiting".into()), 0, "FG"), Some("XeSS FG waiting".into()));
        assert_eq!(fg_badge(None, 1, "FSR"), Some("FSR FG 2x".into()));
        assert_eq!(fg_badge(None, 3, "DLSS"), Some("DLSS FG 4x".into()));
        assert_eq!(fg_badge(None, 0, "DLSS"), None);
        assert_eq!(crate::xefg::badge(), None);
    }

    #[test]
    fn live_menu_tracks_telemetry_resize_and_restart_changes() {
        let mut panel = sample_panel_rt_fixes_page();
        let theme = GlassTheme::from_palette(OverlayPalette::SUNSET);
        let check = |panel: &Panel, w, h, telemetry: TelemetrySnapshot| {
            let model = MenuModel::from_panel(panel, telemetry.clone()).unwrap();
            let (expected, _) = render_menu(&model, w, h, &theme).unwrap();
            let (actual, layout) = render_live_menu(panel, w, h, &theme, telemetry).unwrap();
            assert!(actual.pixels == expected.pixels);
            assert!(!layout.row_rects.spilled());
        };
        check(&panel, 1280, 720, TelemetrySnapshot::default());
        check(&panel, 1280, 720, sample_telemetry());
        check(&panel, 1600, 900, sample_telemetry());
        let rule = panel.rows.iter().rposition(|r| r.band == Band::Rule).unwrap();
        panel.rows[rule - 1].spans[0].text = "Restart required: XeSS FG 2x".into();
        check(&panel, 1600, 900, sample_telemetry());
    }

    #[test]
    fn a_restart_required_status_is_a_banner() {
        assert_eq!(status_heading(""), ("SESSION SNAPSHOT", false));
        assert_eq!(status_heading("DLSS Preset K, 2x."), ("ENGINE & STATUS", false));
        assert_eq!(status_heading("Restart required: XeSS FG 2x"), ("RESTART REQUIRED", true));
        assert_eq!(status_heading("Ré"), ("ENGINE & STATUS", false));
    }

    #[test]
    fn panel_parser_extracts_six_tabs_controls_slider_inspector_and_hints() {
        let panel = sample_panel_rt_fixes_page();
        assert!(is_settings_menu(&panel));
        let model = MenuModel::from_panel(&panel, sample_telemetry()).expect("valid menu model");
        assert_eq!(model.tabs, vec!["Display", "RT & Fixes", "HDR & FX", "Quality", "Controls", "System"]);
        assert_eq!(model.active_tab, 1);
        assert_eq!(model.cursor_one_based, 3);
        assert_eq!(model.total_items, 24);
        assert_eq!(model.rows.len(), 14);
        assert!(matches!(model.rows[0].control, RowControl::Toggle { on: true, is_default: false }));
        assert!(matches!(model.rows[1].control, RowControl::Toggle { on: false, is_default: true }));
        assert!(matches!(model.rows[2].control, RowControl::SegmentedEdit { ref value } if value == "crisp"));
        assert!(matches!(model.rows[9].control, RowControl::Slider { reset_enabled: true, .. }));
        assert!(matches!(model.rows[12].control, RowControl::EnvLocked { ref value } if value == "ultra"));
    }

    #[test]
    fn command_deck_is_left_docked_with_vertical_rail_across_resolutions() {
        let panel = sample_panel_rt_fixes_page();
        let model = MenuModel::from_panel(&panel, sample_telemetry()).unwrap();
        let theme = GlassTheme::from_palette(OverlayPalette::SUNSET);

        for (w, h) in [(1280, 720), (1920, 1080), (2560, 1440), (3440, 1440), (3840, 2160)] {
            let (canvas, layout) = render_menu(&model, w, h, &theme)
                .unwrap_or_else(|| panic!("menu must fit {w}x{h}"));
            assert!(canvas.width <= w && canvas.height <= h, "{w}x{h}");
            // Must be strictly LEFT-docked so center & right of screen stay unobstructed!
            assert!(layout.origin_x <= 60.0 * layout.scale + 1.0, "must dock left at {w}x{h}");
            assert!(layout.origin_x + canvas.width as f32 <= w as f32 * 0.56, "must leave center/right clear at {w}x{h}");
            // Left vertical rail sits cleanly to the left of the workspace.
            assert!((layout.rail.right() - layout.workspace.x).abs() < 0.5);
            assert!(layout.header.bottom() <= layout.list_area.y + 0.5);
            assert!(layout.list_area.bottom() <= layout.inspector.y + 0.5);
            assert!(layout.inspector.bottom() <= layout.footer.y + 0.5);
            assert_eq!(layout.tab_rects.len(), 6);
            assert_eq!(layout.row_rects.len(), 14);
            assert_eq!(layout.sliders.len(), 1);
            // Vertical tabs are stacked non-overlapping inside the left rail.
            for pair in layout.tab_rects.windows(2) {
                assert!(pair[0].bottom() <= pair[1].y);
            }
            assert_eq!(canvas.pixels[0][3], 0, "outer corner stays transparent");
            let center = canvas.pixels[((canvas.height / 2) * canvas.width + canvas.width / 2) as usize];
            assert!(center[3] > 200, "command deck must have rich readable opacity");
        }
        assert!(render_menu(&model, 320, 200, &theme).is_none());
    }

    #[test]
    fn menu_state_navigation_pointer_hit_testing_and_zero_work_when_closed() {
        let theme = GlassTheme::from_palette(OverlayPalette::SUNSET);
        let mut state = sample_interactive_state();

        assert!(!state.is_open());
        assert!(state.paint_if_open(1920, 1080, &theme).is_none());
        assert!(!state.handle_action(MenuAction::Down));
        assert_eq!(state.generation(), 0);

        state.open();
        assert!(state.handle_action(MenuAction::Confirm));
        assert!(state.editing);
        assert!(state.handle_action(MenuAction::Right));
        assert!(state.handle_action(MenuAction::Confirm));
        assert!(!state.editing);

        assert!(state.handle_action(MenuAction::Down));
        assert!(state.handle_action(MenuAction::Confirm));
        assert!(matches!(
            state.pages[0].items[1].control,
            SettingControl::Toggle { value: false, .. }
        ));

        let model = state.to_model();
        let layout = MenuLayout::compute(&model, 1920, 1080).unwrap();
        let to_uv = |rx: f32, ry: f32| -> [f32; 2] {
            [(layout.origin_x + rx) / 1920.0, (layout.origin_y + ry) / 1080.0]
        };

        // Click vertical tab 1 ("RT & Fixes").
        let t1 = layout.tab_rects[1];
        let uv_t1 = to_uv(t1.x + t1.w * 0.5, t1.center_y());
        assert_eq!(state.handle_pointer_down(1920, 1080, uv_t1), Some(HitTarget::Tab(1)));
        assert_eq!(state.active_tab, 1);

        assert!(state.handle_action(MenuAction::PrevTab));
        assert_eq!(state.active_tab, 0);

        // Click rocker toggle on row 1.
        let tog = layout.toggle_rects[1].unwrap();
        let uv_tog = to_uv(tog.x + tog.w * 0.5, tog.center_y());
        assert_eq!(state.handle_pointer_down(1920, 1080, uv_tog), Some(HitTarget::Toggle(1)));
        assert!(matches!(
            state.pages[0].items[1].control,
            SettingControl::Toggle { value: true, .. }
        ));

        // Drag slider to max, then click RST.
        let sl = layout.sliders[0];
        let uv_max = to_uv(sl.track_rect.right(), sl.track_rect.center_y());
        assert_eq!(state.handle_pointer_down(1920, 1080, uv_max), Some(HitTarget::SliderTrack(2)));
        assert!(matches!(
            state.pages[0].items[2].control,
            SettingControl::Slider { value, .. } if (value - 120.0).abs() < 0.01
        ));
        state.handle_pointer_up();
        let uv_reset = to_uv(sl.reset_rect.x + sl.reset_rect.w * 0.5, sl.reset_rect.center_y());
        assert_eq!(state.handle_pointer_down(1920, 1080, uv_reset), Some(HitTarget::SliderReset(2)));
        assert!(matches!(
            state.pages[0].items[2].control,
            SettingControl::Slider { value, .. } if (value - 80.0).abs() < 0.01
        ));

        assert!(state.handle_action(MenuAction::Back));
        assert!(!state.is_open());
    }

    #[test]
    fn painted_fov_slider_hit_testing_maps_exact_grid_columns() {
        let panel = sample_panel_rt_fixes_page();
        let model = MenuModel::from_panel(&panel, sample_telemetry()).unwrap();
        for (w, h) in [(1280u32, 720u32), (1920, 1080), (2560, 1440), (3840, 2160)] {
            let layout = MenuLayout::compute(&model, w, h).unwrap();
            let sl = layout.sliders[0];
            let to_uv = |lx: f32, ly: f32| -> [f32; 2] {
                [(layout.origin_x + lx) / w as f32, (layout.origin_y + ly) / h as f32]
            };
            let left_col = layout
                .slider_column(w, h, to_uv(sl.track_rect.x, sl.track_rect.center_y()), false)
                .unwrap();
            let right_col = layout
                .slider_column(w, h, to_uv(sl.track_rect.right(), sl.track_rect.center_y()), false)
                .unwrap();
            let reset_col = layout
                .slider_column(
                    w,
                    h,
                    to_uv(sl.reset_rect.x + sl.reset_rect.w * 0.5, sl.reset_rect.center_y()),
                    false,
                )
                .unwrap();
            assert!((left_col - 34.0).abs() < 0.05, "{w}x{h}: {left_col}");
            assert!((right_col - 57.0).abs() < 0.05, "{w}x{h}: {right_col}");
            assert!((60.0..67.0).contains(&reset_col), "{w}x{h}: {reset_col}");
            assert!(layout.slider_column(w, h, [0.5, 0.02], false).is_none());
            assert!(layout.slider_column(w, h, [0.5, 0.02], true).is_some());
        }
    }

    #[test]
    fn screenshot_toast_renders_cleanly() {
        let toast = Panel::screenshot(
            "PHOTO SAVED",
            r"Pictures\VCRR\2026-12-30_09-45-00.png",
            "HDR",
            true,
        );
        assert!(is_screenshot_toast(&toast));
        assert!(is_settings_menu(&toast));
        assert!(MenuModel::from_panel(&toast, TelemetrySnapshot::default()).is_none());
        let (pw, ph, pixels, layout) = paint_settings_panel_premul(&toast, 1920, 1080).unwrap();
        assert_eq!(pixels.len(), (pw * ph) as usize);
        assert_eq!(layout.origin_x as u32, (1920 - pw) / 2);
        assert!(pixels.iter().all(|&[r, g, b, a]| r.max(g).max(b) <= a));
        assert!(pixels.iter().any(|pixel| pixel[3] > 220));
    }

    #[test]
    fn render_1080p_preview_png_when_requested() {
        let Some(out_path) = std::env::var_os("VCRR_MENU_PREVIEW_OUT") else {
            return;
        };
        let (w, h) = (1920u32, 1080u32);
        let mut scene = Canvas::new(w, h);
        // Clean night-city backdrop so we can inspect left-docked placement, contrast,
        // typography, and unobstructed center/right visibility.
        scene.fill_rounded_rect_grad_v(
            Rect::new(0.0, 0.0, w as f32, h as f32),
            0.0,
            [14, 22, 38, 255],
            [24, 30, 44, 255],
        );
        scene.fill_radial_glow(
            w as f32 * 0.62,
            h as f32 * 0.45,
            620.0,
            340.0,
            [255, 168, 92, 96],
            Rect::new(0.0, 0.0, w as f32, h as f32),
            0.0,
        );
        scene.fill_radial_glow(
            w as f32 * 0.35,
            h as f32 * 0.55,
            520.0,
            300.0,
            [137, 207, 240, 62],
            Rect::new(0.0, 0.0, w as f32, h as f32),
            0.0,
        );

        let panel = sample_panel_rt_fixes_page();
        let model = MenuModel::from_panel(&panel, sample_telemetry()).unwrap();
        let theme = GlassTheme::from_palette(OverlayPalette::SUNSET);
        let (menu_canvas, layout) = render_menu(&model, w, h, &theme).unwrap();
        menu_canvas.composite_onto(&mut scene, layout.origin_x as i32, layout.origin_y as i32);

        let rgb = scene.composite_over_rgb([0, 0, 0]);
        let png = encode_png_rgb(w, h, &rgb);
        let path = std::path::PathBuf::from(out_path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create preview dir");
        }
        std::fs::write(&path, png).expect("write preview PNG");
        assert!(path.is_file());
    }
}
