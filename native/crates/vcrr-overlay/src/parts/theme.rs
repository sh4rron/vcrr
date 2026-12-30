//! Theme palette and Glassmorphism design tokens for VCRR in-game overlays.
//!
//! Mirrors the VCRR launcher's CSS design tokens (`launcher/src/theme.css`,
//! `launcher/src/vcrr-ui.css`, `launcher/src/shell.css`), defaulting to the
//! signature **Sunset** theme (deep midnight navy glass, Vice Sunset pink/coral
//! & warm VCRR amber accents, ice-blue glass borders, and the Chrome-Pink-Cobalt
//! top horizon beam) while preserving 100% compatibility with every
//! `VCRR_OVERLAY_THEME` preset (`sunset`/`vcrr`, `ember`, `obsidian`, `paper`,
//! `zinc`, `chalk`, `ink`) and custom `key=#rrggbb` token overrides.

use std::sync::OnceLock;

/// Shared geometry tokens (logical px, multiplied by each overlay's scale)
/// used by both the F9 performance panel and the F10 settings menu so the two
/// read as one family. Radii mirror the launcher's `--vcrr-radius` (14px) and
/// `--vcrr-radius-sm` (8px).
pub(crate) mod metrics {
    /// Large bento card radius (hero card, settings / inspector cards).
    pub(crate) const RADIUS_CARD: f32 = 12.0;
    /// Small tile / row / nested well radius.
    pub(crate) const RADIUS_TILE: f32 = 8.0;
    /// Tight inner radius (graph well, value pills, keycaps).
    pub(crate) const RADIUS_INNER: f32 = 6.0;
    /// Height of the slim single-colour usage meters (GPU, VRAM).
    pub(crate) const METER_H: f32 = 5.0;
}

/// Base 13-token palette shared by every in-game overlay (F9 performance HUD,
/// F10 VCRR settings menu, pipeline progress bar, and advisor alerts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OverlayPalette {
    pub(crate) name: &'static str,
    pub(crate) bg: [u8; 3],
    pub(crate) bg_elevated: [u8; 3],
    pub(crate) surface: [u8; 3],
    pub(crate) surface_hover: [u8; 3],
    pub(crate) border: [u8; 3],
    pub(crate) border_strong: [u8; 3],
    pub(crate) fg: [u8; 3],
    pub(crate) fg_muted: [u8; 3],
    pub(crate) fg_subtle: [u8; 3],
    pub(crate) accent: [u8; 3],
    pub(crate) ok: [u8; 3],
    pub(crate) warn: [u8; 3],
    pub(crate) danger: [u8; 3],
}

/// Linear RGB interpolation between `a` and `b` at factor `t` in `[0, 1]`.
pub(crate) fn blend(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| {
        (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    })
}

/// Pairs an RGB colour with an explicit opacity byte (`0..=255`).
#[inline]
pub(crate) const fn rgba([r, g, b]: [u8; 3], a: u8) -> [u8; 4] {
    [r, g, b, a]
}

fn parse_hex_rgb(value: &str) -> Option<[u8; 3]> {
    let hex = value.trim().strip_prefix('#').unwrap_or(value.trim());
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

/// Perceived Rec.709 luminance (`0.0..=255.0`).
pub(crate) fn luma([r, g, b]: [u8; 3]) -> f32 {
    0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)
}

impl OverlayPalette {
    /// VCRR's default theme: deep midnight glass with baby-blue (#89CFF0) accents.
    pub(crate) const SUNSET: Self = Self {
        name: "VCRR",
        bg: [0x09, 0x0d, 0x16],
        bg_elevated: [0x0f, 0x16, 0x24],
        surface: [0x15, 0x20, 0x33],
        surface_hover: [0x1d, 0x2c, 0x46],
        border: [0x22, 0x36, 0x54],
        border_strong: [0x47, 0x76, 0xa8],
        fg: [0xf3, 0xf7, 0xff],
        fg_muted: [0xa9, 0xc2, 0xe8],
        fg_subtle: [0x6d, 0x8c, 0xc0],
        accent: [0x89, 0xcf, 0xf0],
        ok: [0x5e, 0xea, 0xd4],
        warn: [0xfb, 0xbf, 0x24],
        danger: [0xfb, 0x71, 0x85],
    };

    pub(crate) const EMBER: Self = Self {
        name: "EMBER",
        bg: [0x0c, 0x0b, 0x0a],
        bg_elevated: [0x14, 0x12, 0x10],
        surface: [0x1c, 0x19, 0x17],
        surface_hover: [0x26, 0x22, 0x1f],
        border: [0x2a, 0x25, 0x22],
        border_strong: [0x43, 0x3b, 0x35],
        fg: [0xf5, 0xf2, 0xee],
        fg_muted: [0xa8, 0x9f, 0x96],
        fg_subtle: [0x73, 0x6a, 0x62],
        accent: [0xf9, 0x73, 0x16],
        ok: [0x4a, 0xde, 0x80],
        warn: [0xfb, 0xbf, 0x24],
        danger: [0xf8, 0x71, 0x71],
    };

    pub(crate) const OBSIDIAN: Self = Self {
        name: "OBSIDIAN",
        bg: [0x0c, 0x0c, 0x0c],
        bg_elevated: [0x12, 0x12, 0x12],
        surface: [0x18, 0x18, 0x18],
        surface_hover: [0x22, 0x22, 0x22],
        border: [0x26, 0x26, 0x26],
        border_strong: [0x3e, 0x3e, 0x3e],
        fg: [0xf2, 0xf2, 0xf2],
        fg_muted: [0xa3, 0xa3, 0xa3],
        fg_subtle: [0x6e, 0x6e, 0x6e],
        accent: [0xf5, 0xf5, 0xf5],
        ok: [0x7f, 0xa6, 0x8a],
        warn: [0xbf, 0xa0, 0x6c],
        danger: [0xbf, 0x75, 0x75],
    };

    pub(crate) const PAPER: Self = Self {
        name: "PAPER",
        bg: [0xf7, 0xf6, 0xf3],
        bg_elevated: [0xfd, 0xfd, 0xfc],
        surface: [0xef, 0xed, 0xe8],
        surface_hover: [0xe5, 0xe2, 0xdb],
        border: [0xde, 0xdb, 0xd4],
        border_strong: [0xb5, 0xb0, 0xa6],
        fg: [0x14, 0x14, 0x13],
        fg_muted: [0x52, 0x50, 0x4c],
        fg_subtle: [0x82, 0x7f, 0x78],
        accent: [0x14, 0x14, 0x13],
        ok: [0x3f, 0x6b, 0x4b],
        warn: [0x8f, 0x6c, 0x2e],
        danger: [0x94, 0x3d, 0x3d],
    };

    pub(crate) const ZINC: Self = Self {
        name: "ZINC",
        bg: [0x18, 0x18, 0x1b],
        bg_elevated: [0x1f, 0x1f, 0x23],
        surface: [0x27, 0x27, 0x2c],
        surface_hover: [0x31, 0x31, 0x38],
        border: [0x32, 0x32, 0x3a],
        border_strong: [0x4d, 0x4d, 0x59],
        fg: [0xf4, 0xf4, 0xf6],
        fg_muted: [0xa1, 0xa1, 0xaa],
        fg_subtle: [0x71, 0x71, 0x7a],
        accent: [0xf4, 0xf4, 0xf6],
        ok: [0x7e, 0xa6, 0x8d],
        warn: [0xc2, 0xa4, 0x6e],
        danger: [0xc2, 0x78, 0x7c],
    };

    pub(crate) const CHALK: Self = Self {
        name: "CHALK",
        bg: [0xe6, 0xe6, 0xe4],
        bg_elevated: [0xf0, 0xf0, 0xee],
        surface: [0xdc, 0xdc, 0xd9],
        surface_hover: [0xd0, 0xd0, 0xcc],
        border: [0xc4, 0xc4, 0xc0],
        border_strong: [0x92, 0x92, 0x8d],
        fg: [0x17, 0x17, 0x17],
        fg_muted: [0x4a, 0x4a, 0x48],
        fg_subtle: [0x72, 0x72, 0x6f],
        accent: [0x1a, 0x1a, 0x1a],
        ok: [0x38, 0x61, 0x44],
        warn: [0x87, 0x64, 0x28],
        danger: [0x8c, 0x38, 0x38],
    };

    pub(crate) const INK: Self = Self {
        name: "INK",
        bg: [0x00, 0x00, 0x00],
        bg_elevated: [0x08, 0x08, 0x08],
        surface: [0x11, 0x11, 0x11],
        surface_hover: [0x1d, 0x1d, 0x1d],
        border: [0x2c, 0x2c, 0x2c],
        border_strong: [0x68, 0x68, 0x68],
        fg: [0xff, 0xff, 0xff],
        fg_muted: [0xc2, 0xc2, 0xc2],
        fg_subtle: [0x80, 0x80, 0x80],
        accent: [0xff, 0xff, 0xff],
        ok: [0xff, 0xff, 0xff],
        warn: [0xb8, 0xb8, 0xb8],
        danger: [0xff, 0xff, 0xff],
    };

    pub(crate) fn from_preset(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "sunset" | "vcrr" => Some(Self::SUNSET),
            "ember" => Some(Self::EMBER),
            "obsidian" => Some(Self::OBSIDIAN),
            "paper" => Some(Self::PAPER),
            "zinc" => Some(Self::ZINC),
            "chalk" => Some(Self::CHALK),
            "ink" => Some(Self::INK),
            _ => None,
        }
    }

    pub(crate) fn parse(spec: &str) -> Self {
        let mut p = Self::SUNSET;
        for part in spec.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            if let Some((key, val)) = part.split_once('=') {
                if key.eq_ignore_ascii_case("preset") {
                    if let Some(preset) = Self::from_preset(val) {
                        p = preset;
                    }
                    continue;
                }
                let Some(rgb) = parse_hex_rgb(val) else { continue };
                match key.trim().to_ascii_lowercase().as_str() {
                    "bg" => p.bg = rgb,
                    "bg-elevated" => p.bg_elevated = rgb,
                    "surface" => p.surface = rgb,
                    "surface-hover" => p.surface_hover = rgb,
                    "border" => p.border = rgb,
                    "border-strong" => p.border_strong = rgb,
                    "fg" => p.fg = rgb,
                    "fg-muted" => p.fg_muted = rgb,
                    "fg-subtle" => p.fg_subtle = rgb,
                    "accent" => p.accent = rgb,
                    "ok" => p.ok = rgb,
                    "warn" => p.warn = rgb,
                    "danger" => p.danger = rgb,
                    _ => {}
                }
            } else if let Some(preset) = Self::from_preset(part) {
                p = preset;
            }
        }
        p
    }

    pub(crate) fn selected_band(&self) -> [u8; 3] {
        blend(self.surface, self.accent, 0.20)
    }

    pub(crate) fn text(&self) -> [u8; 3] {
        blend(self.fg, self.fg_muted, 0.12)
    }

    pub(crate) fn is_sunset(&self) -> bool {
        self.name == "VCRR" && self.bg == Self::SUNSET.bg && self.accent == Self::SUNSET.accent
    }

    pub(crate) fn is_light(&self) -> bool {
        luma(self.bg) > 128.0
    }
}

/// Full Glassmorphism UI palette derived from an [`OverlayPalette`].
#[derive(Debug, Clone, Copy)]
// Every preset fills the full token set; the minimal panels use a subset.
#[allow(dead_code)]
pub(crate) struct GlassTheme {
    pub(crate) palette: OverlayPalette,
    pub(crate) is_light: bool,

    // Outer floating shell glass backdrop
    pub(crate) shell_top: [u8; 4],
    pub(crate) shell_bottom: [u8; 4],
    pub(crate) header_top: [u8; 4],
    pub(crate) header_bottom: [u8; 4],
    pub(crate) footer_bg: [u8; 4],

    // Bento cards & nested surfaces
    pub(crate) card_top: [u8; 4],
    pub(crate) card_bottom: [u8; 4],
    pub(crate) card_nested: [u8; 4],
    pub(crate) pill_rail_bg: [u8; 4],
    pub(crate) pill_bg: [u8; 4],

    // Borders & top specular glass highlights
    pub(crate) border_outer: [u8; 4],
    pub(crate) border_card: [u8; 4],
    pub(crate) border_focus: [u8; 4],
    pub(crate) top_sheen: [u8; 4],
    pub(crate) divider: [u8; 4],

    // Signature gradients & VCRR accents
    pub(crate) accent_primary: [u8; 3],
    pub(crate) accent_warm: [u8; 3],
    pub(crate) accent_cool: [u8; 3],
    pub(crate) active_tab_start: [u8; 3],
    pub(crate) active_tab_end: [u8; 3],
    pub(crate) active_tab_fg: [u8; 3],
    pub(crate) horizon_stops: [(f32, [u8; 4]); 5],

    // Ambient glass corner glows (radial)
    pub(crate) glow_tl: [u8; 4],
    pub(crate) glow_tr: [u8; 4],
    pub(crate) glow_br: [u8; 4],

    // Interactive row states
    pub(crate) row_alt: [u8; 4],
    pub(crate) row_hover: [u8; 4],
    pub(crate) row_sel_left: [u8; 4],
    pub(crate) row_sel_right: [u8; 4],
    pub(crate) row_sel_border: [u8; 4],

    // Widgets: toggles, sliders, segmented edit pill, keycaps
    pub(crate) toggle_on_start: [u8; 3],
    pub(crate) toggle_on_end: [u8; 3],
    pub(crate) toggle_off_bg: [u8; 4],
    pub(crate) toggle_thumb: [u8; 3],
    pub(crate) slider_track: [u8; 4],
    pub(crate) slider_fill_start: [u8; 3],
    pub(crate) slider_fill_end: [u8; 3],
    pub(crate) keycap_bg: [u8; 4],
    pub(crate) keycap_border: [u8; 4],
    pub(crate) shadow_rgb: [u8; 3],
    pub(crate) shadow_alpha: f32,

    // Live readouts: one calm blue for FPS, frame time and usage meters
    // (never recoloured by value).
    pub(crate) metric: [u8; 3],
    pub(crate) meter_track: [u8; 4],
    /// Optional Vice backdrop for the shell (165deg stops, alpha scaled
    /// by the shell opacity); `None` keeps the plain vertical glass.
    pub(crate) shell_vice: Option<[(f32, [u8; 4]); 3]>,
    /// Optional neon gradient for the frame-time line.
    pub(crate) graph_stops: Option<[(f32, [u8; 4]); 3]>,
}

impl GlassTheme {
    pub(crate) fn from_palette(p: OverlayPalette) -> Self {
        let is_light = p.is_light();
        let is_sunset = p.is_sunset();

        if is_sunset {
            // Signature VCRR theme: midnight-slate glass + baby-blue (#89CFF0 / #B8E6FF / #5EB2E6) accents.
            let baby_blue = [0x89, 0xcf, 0xf0];
            let baby_light = [0xb8, 0xe6, 0xff];
            let baby_deep = [0x5e, 0xb2, 0xe6];
            let mint_ok = [0x3d, 0xdc, 0x97];
            return Self {
                palette: p,
                is_light: false,
                shell_top: [0x0b, 0x0f, 0x17, 234],
                shell_bottom: [0x08, 0x0c, 0x14, 240],
                header_top: [0x0c, 0x12, 0x1e, 190],
                header_bottom: [0x10, 0x18, 0x26, 150],
                footer_bg: [0x09, 0x0d, 0x16, 180],
                card_top: [0x13, 0x1a, 0x26, 224],
                card_bottom: [0x0f, 0x15, 0x21, 232],
                card_nested: [0x15, 0x20, 0x30, 228],
                pill_rail_bg: [0x0c, 0x12, 0x1d, 230],
                pill_bg: [0x16, 0x22, 0x33, 215],
                border_outer: [0x89, 0xcf, 0xf0, 88],
                border_card: [0x89, 0xcf, 0xf0, 52],
                border_focus: [0x89, 0xcf, 0xf0, 165],
                top_sheen: [0xb8, 0xe6, 0xff, 54],
                divider: [0x89, 0xcf, 0xf0, 42],
                accent_primary: baby_blue,
                accent_warm: baby_light,
                accent_cool: baby_deep,
                active_tab_start: baby_deep,
                active_tab_end: baby_light,
                active_tab_fg: [0x09, 0x0d, 0x16],
                horizon_stops: [
                    (0.00, [0x5e, 0xb2, 0xe6, 220]),
                    (0.26, [0x89, 0xcf, 0xf0, 250]),
                    (0.50, [0xb8, 0xe6, 0xff, 255]),
                    (0.76, [0x89, 0xcf, 0xf0, 250]),
                    (1.00, [0x5e, 0xb2, 0xe6, 220]),
                ],
                glow_tl: [0x89, 0xcf, 0xf0, 24],
                glow_tr: [0xb8, 0xe6, 0xff, 16],
                glow_br: [0x5e, 0xb2, 0xe6, 20],
                row_alt: [0x16, 0x20, 0x30, 64],
                row_hover: [0x89, 0xcf, 0xf0, 34],
                row_sel_left: [0x89, 0xcf, 0xf0, 52],
                row_sel_right: [0x5e, 0xb2, 0xe6, 28],
                row_sel_border: [0x89, 0xcf, 0xf0, 132],
                toggle_on_start: baby_deep,
                toggle_on_end: baby_light,
                toggle_off_bg: [0x1a, 0x24, 0x36, 228],
                toggle_thumb: [0xff, 0xff, 0xff],
                slider_track: [0x19, 0x24, 0x34, 236],
                slider_fill_start: baby_deep,
                slider_fill_end: baby_light,
                keycap_bg: [0x14, 0x1d, 0x2b, 225],
                keycap_border: [0x89, 0xcf, 0xf0, 72],
                shadow_rgb: [0x03, 0x06, 0x0c],
                shadow_alpha: 0.62,
                metric: mint_ok,
                meter_track: [0x15, 0x1e, 0x2a, 235],
                shell_vice: None,
                graph_stops: None,
            };
        }

        if is_light {
            let accent_fg = [0xfd, 0xfd, 0xfc];
            let warm = p.warn;
            let cool = p.ok;
            return Self {
                palette: p,
                is_light: true,
                shell_top: rgba(p.bg_elevated, 232),
                shell_bottom: rgba(p.bg, 238),
                header_top: rgba(p.bg_elevated, 150),
                header_bottom: rgba(p.surface, 130),
                footer_bg: rgba(p.surface, 140),
                card_top: rgba(p.bg_elevated, 218),
                card_bottom: rgba(p.surface, 200),
                card_nested: rgba(p.surface, 225),
                pill_rail_bg: rgba(p.surface_hover, 225),
                pill_bg: rgba(p.bg_elevated, 230),
                border_outer: rgba(p.border_strong, 145),
                border_card: rgba(p.border_strong, 96),
                border_focus: rgba(p.accent, 175),
                top_sheen: [0xff, 0xff, 0xff, 160],
                divider: rgba(p.border_strong, 72),
                accent_primary: p.accent,
                accent_warm: warm,
                accent_cool: cool,
                active_tab_start: p.accent,
                active_tab_end: blend(p.accent, p.border_strong, 0.25),
                active_tab_fg: accent_fg,
                horizon_stops: [
                    (0.00, rgba(p.border_strong, 160)),
                    (0.25, rgba(p.fg_muted, 200)),
                    (0.50, rgba(p.accent, 235)),
                    (0.75, rgba(p.fg_muted, 200)),
                    (1.00, rgba(p.border_strong, 160)),
                ],
                glow_tl: rgba(p.accent, 12),
                glow_tr: rgba(p.warn, 12),
                glow_br: rgba(p.ok, 10),
                row_alt: rgba(p.surface, 90),
                row_hover: rgba(p.surface_hover, 170),
                row_sel_left: rgba(p.accent, 28),
                row_sel_right: rgba(p.accent, 14),
                row_sel_border: rgba(p.accent, 120),
                toggle_on_start: p.accent,
                toggle_on_end: blend(p.accent, p.ok, 0.35),
                toggle_off_bg: rgba(p.surface_hover, 235),
                toggle_thumb: [0xff, 0xff, 0xff],
                slider_track: rgba(p.border, 240),
                slider_fill_start: p.accent,
                slider_fill_end: blend(p.accent, p.ok, 0.30),
                keycap_bg: rgba(p.bg_elevated, 245),
                keycap_border: rgba(p.border_strong, 140),
                shadow_rgb: [0x14, 0x14, 0x14],
                shadow_alpha: 0.34,
                metric: [0x25, 0x63, 0xeb],
                meter_track: rgba(p.border, 240),
                shell_vice: None,
                graph_stops: None,
            };
        }

        // Dark custom / non-Sunset presets (Ember, Obsidian, Zinc, Ink, custom overrides).
        let active_fg = if luma(p.accent) > 155.0 { p.bg } else { [0xff, 0xff, 0xff] };
        let accent_end = blend(p.accent, p.warn, 0.35);
        Self {
            palette: p,
            is_light: false,
            shell_top: rgba(p.bg_elevated, 216),
            shell_bottom: rgba(p.bg, 224),
            header_top: rgba(p.bg, 120),
            header_bottom: rgba(p.bg_elevated, 96),
            footer_bg: rgba(p.bg, 110),
            card_top: rgba(p.bg_elevated, 198),
            card_bottom: rgba(p.bg, 214),
            card_nested: rgba(p.surface, 196),
            pill_rail_bg: rgba(p.bg, 214),
            pill_bg: rgba(p.surface, 198),
            border_outer: rgba(p.border_strong, 125),
            border_card: rgba(p.border_strong, 88),
            border_focus: rgba(p.accent, 155),
            top_sheen: rgba(p.fg, 36),
            divider: rgba(p.border_strong, 68),
            accent_primary: p.accent,
            accent_warm: p.warn,
            accent_cool: p.ok,
            active_tab_start: p.accent,
            active_tab_end: accent_end,
            active_tab_fg: active_fg,
            horizon_stops: [
                (0.00, rgba(p.border_strong, 190)),
                (0.28, rgba(p.accent, 235)),
                (0.50, rgba(p.fg, 240)),
                (0.76, rgba(p.accent, 235)),
                (1.00, rgba(p.warn, 210)),
            ],
            glow_tl: rgba(p.accent, 26),
            glow_tr: rgba(p.warn, 16),
            glow_br: rgba(p.border_strong, 24),
            row_alt: rgba(p.surface, 56),
            row_hover: rgba(p.surface_hover, 130),
            row_sel_left: rgba(p.accent, 48),
            row_sel_right: rgba(p.surface_hover, 110),
            row_sel_border: rgba(p.accent, 128),
            toggle_on_start: p.accent,
            toggle_on_end: accent_end,
            toggle_off_bg: rgba(p.surface, 230),
            toggle_thumb: if luma(p.accent) > 200.0 { p.bg } else { [0xff, 0xff, 0xff] },
            slider_track: rgba(p.surface_hover, 230),
            slider_fill_start: p.accent,
            slider_fill_end: accent_end,
            keycap_bg: rgba(p.surface, 224),
            keycap_border: rgba(p.border_strong, 120),
            shadow_rgb: [0x00, 0x00, 0x00],
            shadow_alpha: 0.60,
            metric: [0x60, 0xa5, 0xfa],
            meter_track: rgba(p.surface_hover, 210),
            shell_vice: None,
            graph_stops: None,
        }
    }
}

pub(crate) fn palette() -> &'static OverlayPalette {
    static PALETTE: OnceLock<OverlayPalette> = OnceLock::new();
    PALETTE.get_or_init(|| {
        std::env::var("VCRR_OVERLAY_THEME")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(|s| OverlayPalette::parse(&s))
            .unwrap_or(OverlayPalette::SUNSET)
    })
}

pub(crate) fn glass_theme() -> &'static GlassTheme {
    static GLASS: OnceLock<GlassTheme> = OnceLock::new();
    GLASS.get_or_init(|| GlassTheme::from_palette(*palette()))
}
