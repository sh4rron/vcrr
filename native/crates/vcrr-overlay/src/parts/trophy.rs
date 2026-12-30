//! The notice of an unlocked trophy, in the look of the F9 panel, the F10 menu
//! and the launcher: a chrome cup drops in at the middle of the top, a glass
//! card opens out of it, and both go up again. [`Show`] paints it at any
//! moment of its [`LASTS`] seconds, as large and for the place the player chose
//! ([`Look`]); when to paint is its user's affair (`overlay.rs` here,
//! `panels/trophy.rs` in the native version).

use std::sync::OnceLock;

use super::canvas::{Canvas, FontStyle, Rect, TextAlign, sdf_rounded_rect};
use super::theme::{GlassTheme, blend, glass_theme, rgba};

/// The cups (`launcher/src/assets/trophy.png` and `trophy-gold.png`, the one
/// with wings for what is worth most): premultiplied RGBA, zlib.
const CUP_SIDE: u32 = 192;
static CUPS_ZLIB: [&[u8]; 2] = [include_bytes!("trophy.rgba.zlib"), include_bytes!("trophy-gold.rgba.zlib")];

/// How long the notice is there, in seconds.
pub const LASTS: f32 = 5.2;
/// It begins to close so long before its end, and nothing moves between
/// [`SETTLED`] and then.
const CLOSES: f32 = 0.62;
const SETTLED: f32 = 1.5;

/// Lengths before scaling. The card, closed (the cup alone) and at its widest.
const CARD_H: f32 = 92.0;
const CLOSED_W: f32 = 92.0;
const LEAST_W: f32 = 380.0;
const MOST_W: f32 = 640.0;
const RADIUS: f32 = 22.0;
/// From the picture's top or bottom, and room for the shadow around.
const TOP: f32 = 26.0;
const BOTTOM: f32 = 28.0;
const PAD_X: f32 = 30.0;
const PAD_BOTTOM: f32 = 40.0;
/// The cup's picture, which has a margin of its own; the golden one is wider
/// than it is high.
const CUP: f32 = 70.0;
const CUP_RICH: f32 = 84.0;
const CHIP_H: f32 = 34.0;

/// What it says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notice {
    pub heading: String,
    pub name: String,
    pub about: String,
    /// In the chip: a number and what it counts ("5", "G").
    pub worth: String,
    pub unit: String,
    /// One of the few worth most: golden.
    pub rich: bool,
}

fn cup(rich: bool) -> &'static [[u8; 4]] {
    static PIXELS: [OnceLock<Vec<[u8; 4]>>; 2] = [const { OnceLock::new() }; 2];
    PIXELS[rich as usize].get_or_init(|| {
        let count = (CUP_SIDE * CUP_SIDE) as usize;
        let mut raw = vec![0u8; count * 4];
        let (out, rc) = zlib_rs::decompress_slice(&mut raw, CUPS_ZLIB[rich as usize], zlib_rs::InflateConfig::default());
        if rc != zlib_rs::ReturnCode::Ok || out.len() != count * 4 {
            return vec![[0; 4]; count];
        }
        raw.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect()
    })
}

/// Pixels per length for a picture `height` pixels high.
fn scale_for(height: u32) -> f32 {
    (height as f32 / 1080.0).clamp(0.75, 1.75)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Across {
    Left,
    Middle,
    Right,
}

/// How large the player wants the notice, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    size: f32,
    across: Across,
    bottom: bool,
}

impl Look {
    /// `VCRR_ACHIEVEMENT_SIZE`: `small`, `large`, else in between.
    /// `VCRR_ACHIEVEMENT_PLACE`: `top-left`, `top-right`, `bottom-left`,
    /// `bottom`, `bottom-right`, else the middle of the top.
    pub fn chosen() -> Look {
        static LOOK: OnceLock<Look> = OnceLock::new();
        *LOOK.get_or_init(|| {
            let of = |name| std::env::var(name).unwrap_or_default();
            Look::of(&of("VCRR_ACHIEVEMENT_SIZE"), &of("VCRR_ACHIEVEMENT_PLACE"))
        })
    }

    fn of(size: &str, place: &str) -> Look {
        let (across, bottom) = match place {
            "top-left" => (Across::Left, false),
            "top-right" => (Across::Right, false),
            "bottom-left" => (Across::Left, true),
            "bottom" => (Across::Middle, true),
            "bottom-right" => (Across::Right, true),
            _ => (Across::Middle, false),
        };
        let size = match size {
            "small" => 0.72,
            "large" => 1.05,
            _ => 0.85,
        };
        Look { size, across, bottom }
    }

    /// Where a painted notice of this size lies in the picture: at its edge, or
    /// next to the panels that are there already (`others`: left, top, width,
    /// height), unless those reach too far in. `None`: it does not fit.
    pub fn at(self, picture: [u32; 2], [w, h]: [u32; 2], others: &[[u32; 4]]) -> Option<[u32; 2]> {
        let left = picture[0].checked_sub(w)?;
        let lowest = picture[1].checked_sub(h)?;
        let x = match self.across {
            Across::Left => 0,
            Across::Middle => left / 2,
            Across::Right => left,
        };
        let at_edge = if self.bottom { lowest } else { 0 };
        let mut y = at_edge;
        for _ in 0..=others.len() {
            let meets = |&&[ox, oy, ow, oh]: &&[u32; 4]| ox < x + w && ox + ow > x && oy < y + h && oy + oh > y;
            let Some(&[_, oy, _, oh]) = others.iter().find(meets) else { return Some([x, y]) };
            let next = if self.bottom { oy.checked_sub(h) } else { Some(oy + oh) };
            // (Past two thirds of the picture it would lie in the middle of the game.)
            match next.filter(|&next| if self.bottom { 3 * next >= picture[1] } else { 3 * (next + h) <= 2 * picture[1] }) {
                Some(next) => y = next,
                None => break,
            }
        }
        Some([x, at_edge])
    }
}

/// From 0 to 1 while `t` goes from `a` to `b`.
fn part(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}

fn ease_out(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(3)
}

fn ease_both(x: f32) -> f32 {
    if x < 0.5 { 4.0 * x.powi(3) } else { 1.0 - (2.0 - 2.0 * x).powi(3) / 2.0 }
}

/// Goes a little too far and comes back.
fn ease_back(x: f32) -> f32 {
    1.0 + 2.2 * (x - 1.0).powi(3) + 1.2 * (x - 1.0).powi(2)
}

/// How everything stands at one moment.
#[derive(Clone, Copy, Debug)]
struct Pose {
    /// Of the whole notice.
    opacity: f32,
    /// The card's width, and how far it is from its place towards the edge of
    /// the picture, before scaling.
    width: f32,
    away: f32,
    text: f32,
    text_right: f32,
    chip: f32,
    chip_size: f32,
    line: f32,
    cup_size: f32,
    /// The light that runs over the cup and the card, while it does.
    shine: Option<f32>,
    sweep: Option<f32>,
}

impl Pose {
    fn at(t: f32, full_w: f32) -> Pose {
        let end = LASTS - CLOSES;
        let up = part(t, end + 0.36, LASTS);
        let drop = ease_back(part(t, 0.0, 0.34));
        let open = ease_both(part(t, 0.30, 0.72)).min(1.0 - ease_both(part(t, end + 0.06, end + 0.42)));
        let comes = ease_out(part(t, 0.50, 0.86));
        let pops = ease_back(part(t, 0.64, 0.94));
        let chip = pops.min(1.0 - part(t, end, end + 0.14));
        let runs = |a, b| Some(part(t, a, b)).filter(|&x| x > 0.0 && x < 1.0);
        Pose {
            opacity: ease_out(part(t, 0.0, 0.22)) * (1.0 - up),
            width: CLOSED_W + (full_w - CLOSED_W) * open,
            away: (1.0 - drop) * 74.0 + up * up * 84.0,
            text: comes.min(1.0 - part(t, end, end + 0.16)),
            text_right: (1.0 - comes) * 18.0,
            chip: (chip * 1.4).clamp(0.0, 1.0),
            chip_size: 0.7 + 0.3 * chip,
            line: ease_out(part(t, 0.18, 0.80)),
            cup_size: if t < 0.34 {
                1.0 + 0.25 * (1.0 - part(t, 0.0, 0.34))
            } else {
                1.0 + 0.09 * (part(t, 0.34, 0.62) * std::f32::consts::PI).sin()
            },
            shine: runs(0.78, 1.22),
            sweep: runs(0.80, 1.45),
        }
    }
}

/// One notice, its texts and its cup painted once for the size of the picture.
pub struct Show {
    s: f32,
    look: Look,
    theme: &'static GlassTheme,
    rich: bool,
    full_w: f32,
    text: Canvas,
    chip: Canvas,
    cup: Canvas,
    glow: Canvas,
}

impl Show {
    /// For a picture `height` pixels high.
    pub fn new(notice: &Notice, height: u32) -> Show {
        let look = Look::chosen();
        Show::themed(notice, scale_for(height) * look.size, look, glass_theme())
    }

    fn themed(notice: &Notice, s: f32, look: Look, theme: &'static GlassTheme) -> Show {
        let chip = chip(notice, s, theme);
        let chip_w = chip.width as f32 / s;
        // The card is as wide as its longest line asks for.
        let around = CLOSED_W + 4.0 + 18.0 + chip_w + 20.0;
        let longest = [
            (FontStyle::Display, HEADING, &notice.heading),
            (FontStyle::UiSemi, NAME, &notice.name),
            (FontStyle::Ui, ABOUT, &notice.about),
        ]
        .into_iter()
        .map(|(style, size, text)| Canvas::measure_text(style, size * s, text).0 / s)
        .fold(0.0, f32::max);
        let full_w = (around + longest + 2.0).clamp(LEAST_W, MOST_W);
        let text = text(notice, full_w - around + 2.0, s, theme);

        let side = (if notice.rich { CUP_RICH } else { CUP } * s).round().max(1.0) as u32;
        let mut cup_at_size = Canvas::new(side, side);
        cup_at_size.draw_premul_rgba_bilinear(Rect::new(0.0, 0.0, side as f32, side as f32), CUP_SIDE, CUP_SIDE, cup(notice.rich));
        let light = if notice.rich { theme.accent_warm } else { theme.accent_primary };
        let glow = glow_of(&cup_at_size, light, (6.0 * s).round().max(1.0) as usize);
        Show { s, look, theme, rich: notice.rich, full_w, text, chip, cup: cup_at_size, glow }
    }

    /// Whether the picture of moment `t` stays as it is for a while: until when.
    pub fn still(t: f32) -> Option<f32> {
        (SETTLED..LASTS - CLOSES).contains(&t).then_some(LASTS - CLOSES)
    }

    /// The notice `t` seconds after it began: its size and its pixels, row by
    /// row, premultiplied RGBA. [`Look::at`] says where it belongs.
    pub fn paint(&self, t: f32) -> ([u32; 2], Vec<[u8; 4]>) {
        let s = self.s;
        let pose = Pose::at(t, self.full_w);
        let width = ((self.full_w + 2.0 * PAD_X) * s).ceil();
        let (below, top) = if self.look.bottom { (BOTTOM, TOP + pose.away) } else { (PAD_BOTTOM, TOP - pose.away) };
        let mut c = Canvas::new(width as u32, ((TOP + CARD_H + below) * s).ceil() as u32);
        // It opens away from the side it is at.
        let left = match self.look.across {
            Across::Left => PAD_X * s,
            Across::Middle => (width - pose.width * s) * 0.5,
            Across::Right => width - (PAD_X + pose.width) * s,
        };
        let card = Rect::new(left, top * s, pose.width * s, CARD_H * s);

        c.drop_shadow_rounded_rect(card, RADIUS * s, 26.0 * s, 10.0 * s, self.theme.shadow_rgb, 0.8 * self.theme.shadow_alpha);
        self.glass(&mut c, card, &pose);

        c.push_clip(card);
        let left = card.x + (CLOSED_W + 4.0 + pose.text_right) * s;
        place(&mut c, &self.text, [left, card.y], 1.0, pose.text, None);
        let half = [self.chip.width as f32 * 0.5, self.chip.height as f32 * 0.5];
        let middle = [card.right() - 20.0 * s - half[0], card.center_y()];
        place(&mut c, &self.chip, [middle[0] - half[0] * pose.chip_size, middle[1] - half[1] * pose.chip_size], pose.chip_size, pose.chip, None);
        c.pop_clip();

        // (The cup and its light may stand out of the card.)
        let middle = [card.x + 46.0 * s, card.y + 45.0 * s];
        let around = |of: &Canvas, down: f32| [middle[0] - of.width as f32 * 0.5 * pose.cup_size, middle[1] + down - of.height as f32 * 0.5 * pose.cup_size];
        place(&mut c, &self.glow, around(&self.glow, 4.0 * s), pose.cup_size, 0.6, None);
        place(&mut c, &self.cup, around(&self.cup, 0.0), pose.cup_size, 1.0, pose.shine);
        let sparks: &[[f32; 4]] = if self.rich {
            &[[76.0, 24.0, 9.0, 0.62], [18.0, 38.0, 6.5, 0.74], [84.0, 64.0, 5.5, 0.86], [28.0, 78.0, 7.0, 1.0], [64.0, 12.0, 6.0, 1.12]]
        } else {
            &[[76.0, 24.0, 8.0, 0.62], [20.0, 36.0, 5.5, 0.74], [82.0, 64.0, 5.0, 0.86]]
        };
        for &[x, y, size, begins] in sparks {
            let grown = (part(t, begins, begins + 0.5) * std::f32::consts::PI).sin();
            spark(&mut c, [card.x + x * s, card.y + y * s], size * grown * s);
        }

        if pose.opacity < 1.0 {
            for pixel in &mut c.pixels {
                *pixel = pixel.map(|v| (f32::from(v) * pose.opacity + 0.5) as u8);
            }
        }
        ([c.width, c.height], c.pixels)
    }

    /// The card: the launcher's evening sky, two lights in it, the horizon
    /// line along its top, a fine edge, and the light that runs over it.
    fn glass(&self, c: &mut Canvas, card: Rect, pose: &Pose) {
        let (s, th) = (self.s, self.theme);
        const OPACITY: f32 = 0.93;
        let sky: [(f32, [f32; 3]); 3] = match th.shell_vice {
            Some(stops) => stops.map(|(at, [r, g, b, _])| (at, [r, g, b].map(f32::from))),
            None => {
                let [top, bottom] = [th.shell_top, th.shell_bottom].map(|[r, g, b, _]| [r, g, b].map(f32::from));
                [(0.0, top), (0.55, mix(top, bottom, 0.55)), (1.0, bottom)]
            }
        };
        let near = if self.rich { th.accent_warm } else { th.accent_primary }.map(f32::from);
        let far = th.accent_warm.map(f32::from);
        let edge = [th.border_outer[0], th.border_outer[1], th.border_outer[2]].map(f32::from);
        let lights = if th.is_light { 0.4 } else { 1.0 };
        let (dx, dy) = (165f32.to_radians().sin(), -165f32.to_radians().cos());
        let half = (card.w * dx + card.h * dy) * 0.5;
        let [mx, my] = [card.x + card.w * 0.5, card.center_y()];
        let glow = |x: f32, y: f32, rx: f32, ry: f32| {
            let far = (x / rx).powi(2) + (y / ry).powi(2);
            if far < 1.0 { (1.0 - far).powi(2) } else { 0.0 }
        };
        let thick = s.max(1.0);
        let from = [card.x, card.y].map(|v| v.floor().max(0.0) as u32);
        let to = [(card.right().ceil().max(0.0) as u32).min(c.width), (card.bottom().ceil().max(0.0) as u32).min(c.height)];
        for y in from[1]..to[1] {
            for x in from[0]..to[0] {
                let [px, py] = [x as f32 + 0.5, y as f32 + 0.5];
                let out = sdf_rounded_rect(px, py, card, RADIUS * s);
                let inside = (0.5 - out).clamp(0.0, 1.0);
                if inside <= 0.0 {
                    continue;
                }
                let [ix, iy] = [px - card.x, py - card.y];
                let t = (((px - mx) * dx + (py - my) * dy + half) / (2.0 * half)).clamp(0.0, 1.0);
                let mut rgb = if t < sky[1].0 {
                    mix(sky[0].1, sky[1].1, t / sky[1].0)
                } else {
                    mix(sky[1].1, sky[2].1, (t - sky[1].0) / (1.0 - sky[1].0))
                };
                rgb = mix(rgb, near, lights * 0.34 * glow(ix - 46.0 * s, iy - 36.0 * s, 130.0 * s, 78.0 * s));
                rgb = mix(rgb, far, lights * 0.24 * glow(ix - 0.96 * card.w, iy - 1.08 * card.h, 190.0 * s, 80.0 * s));
                if let Some(run) = pose.sweep {
                    let at = (-60.0 + run * (self.full_w + 120.0)) * s;
                    let off = (ix - at + (iy - 0.5 * card.h) * 0.32).abs() / (36.0 * s);
                    rgb = mix(rgb, [255.0; 3], 0.14 * (1.0 - off).max(0.0));
                }
                rgb = mix(rgb, edge, f32::from(th.border_outer[3]) / 255.0 * (thick + 0.5 + out).clamp(0.0, 1.0));
                let mut covers = OPACITY;
                // (The line grows from the left, its colours with it.)
                let line = (2.5 * s - iy + 0.5).clamp(0.0, 1.0);
                let long = card.w * pose.line;
                if line > 0.0 && ix < long {
                    let [r, g, b, a] = stop_at(&th.horizon_stops, ix / long);
                    let a = a * line * (long - ix).min(1.0);
                    rgb = mix(rgb, [r, g, b], a);
                    covers += (1.0 - covers) * a;
                }
                c.blend_pixel(x, y, rgb.map(|v| (v + 0.5) as u8), covers * inside);
            }
        }
    }
}

const HEADING: f32 = 12.5;
const NAME: f32 = 21.0;
const ABOUT: f32 = 13.5;

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The colour at `t`, and how much it covers from 0 to 1.
fn stop_at(stops: &[(f32, [u8; 4])], t: f32) -> [f32; 4] {
    let of = |[r, g, b, a]: [u8; 4]| [f32::from(r), f32::from(g), f32::from(b), f32::from(a) / 255.0];
    for pair in stops.windows(2) {
        if t <= pair[1].0 {
            let (a, b) = (of(pair[0].1), of(pair[1].1));
            let k = ((t - pair[0].0) / (pair[1].0 - pair[0].0).max(1e-6)).clamp(0.0, 1.0);
            return std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
        }
    }
    stops.last().map_or([0.0; 4], |&(_, last)| of(last))
}

/// The three lines beside the cup, `wide` at most.
fn text(notice: &Notice, wide: f32, s: f32, theme: &GlassTheme) -> Canvas {
    let mut c = Canvas::new((wide * s).ceil().max(1.0) as u32, (CARD_H * s).ceil() as u32);
    let p = &theme.palette;
    let head = if notice.rich { theme.accent_warm } else { theme.accent_primary };
    let head = if theme.is_light { head } else { blend(head, [255; 3], 0.12) };
    let mut line = |middle: f32, style, size: f32, colour, text: &str| {
        let (_, h) = Canvas::measure_text(style, size * s, text);
        c.draw_text_ellipsis(0.0, middle * s - h * 0.5, wide * s, style, size * s, colour, text);
    };
    // (Without a description the two others stand in the middle.)
    let down = if notice.about.is_empty() { 9.0 } else { 0.0 };
    line(23.0 + down, FontStyle::Display, HEADING, rgba(head, 255), &notice.heading);
    line(45.0 + down, FontStyle::UiSemi, NAME, rgba(p.fg, 255), &notice.name);
    line(68.5, FontStyle::Ui, ABOUT, rgba(p.fg_muted, 255), &notice.about);
    c
}

/// What it is worth, in the launcher's lit edge of blue, pink and gold.
fn chip(notice: &Notice, s: f32, theme: &GlassTheme) -> Canvas {
    const NUMBER: f32 = 16.5;
    const UNIT: f32 = 12.0;
    let (number_w, number_h) = Canvas::measure_text(FontStyle::Display, NUMBER * s, &notice.worth);
    let (unit_w, unit_h) = Canvas::measure_text(FontStyle::Display, UNIT * s, &notice.unit);
    let between = if notice.unit.is_empty() { 0.0 } else { 4.0 * s };
    let width = (number_w + between + unit_w + 27.0 * s).max(CHIP_H * s).ceil();
    let mut c = Canvas::new(width as u32, (CHIP_H * s).ceil() as u32);
    let whole = Rect::new(0.0, 0.0, width, CHIP_H * s);
    let edge = theme.graph_stops.unwrap_or([
        (0.0, rgba(theme.accent_cool, 255)),
        (0.55, rgba(theme.accent_primary, 255)),
        (1.0, rgba(theme.accent_warm, 255)),
    ]);
    c.fill_rounded_rect_stops_angle(whole, 11.0 * s, 120.0, &edge);
    let e = 1.6 * s;
    let inner = Rect::new(e, e, whole.w - 2.0 * e, whole.h - 2.0 * e);
    let [r, g, b, _] = theme.shell_vice.map_or(theme.shell_top, |sky| sky[0].1);
    // (A golden one lets more of the edge's light through.)
    c.fill_rounded_rect(inner, 11.0 * s - e, [r, g, b, if notice.rich { 190 } else { 238 }]);
    let left = (width - number_w - between - unit_w) * 0.5;
    let middle = CHIP_H * s * 0.5;
    c.draw_text(left, middle - number_h * 0.5, FontStyle::Display, NUMBER * s, rgba(theme.palette.fg, 255), TextAlign::Left, &notice.worth);
    c.draw_text(
        left + number_w + between,
        middle - unit_h * 0.5 + 1.2 * s,
        FontStyle::Display,
        UNIT * s,
        rgba(theme.accent_warm, 255),
        TextAlign::Left,
        &notice.unit,
    );
    c
}

/// The light `of` throws behind itself: its shape in one colour, blurred, with
/// room for that around it.
fn glow_of(of: &Canvas, colour: [u8; 3], blur: usize) -> Canvas {
    let room = 3 * blur;
    let (w, h) = (of.width as usize + 2 * room, of.height as usize + 2 * room);
    let mut covers = vec![0f32; w * h];
    for (y, row) in of.pixels.chunks_exact(of.width as usize).enumerate() {
        for (x, pixel) in row.iter().enumerate() {
            covers[(y + room) * w + x + room] = f32::from(pixel[3]) / 255.0;
        }
    }
    // Two running means each way.
    let mut line = Vec::new();
    for _ in 0..2 {
        for y in 0..h {
            mean(&mut covers, y * w, 1, w, blur, &mut line);
        }
        for x in 0..w {
            mean(&mut covers, x, w, h, blur, &mut line);
        }
    }
    let mut out = Canvas::new(w as u32, h as u32);
    for (pixel, &a) in out.pixels.iter_mut().zip(&covers) {
        let [r, g, b] = colour.map(|v| (f32::from(v) * a + 0.5) as u8);
        *pixel = [r, g, b, (255.0 * a + 0.5) as u8];
    }
    out
}

/// Each of the `n` values from `at` on, `step` apart, becomes the mean of those
/// up to `blur` away.
fn mean(all: &mut [f32], at: usize, step: usize, n: usize, blur: usize, line: &mut Vec<f32>) {
    line.clear();
    line.extend((0..n).map(|i| all[at + i * step]));
    let mut sum: f32 = line.iter().take(blur).sum();
    for i in 0..n {
        sum += line.get(i + blur).copied().unwrap_or(0.0);
        if i > blur {
            sum -= line[i - blur - 1];
        }
        all[at + i * step] = (sum / (2 * blur + 1) as f32).max(0.0);
    }
}

/// Lays `of` over `c`, `size` times as large, its corner `at`. `shine`: how far
/// a light has run over it.
fn place(c: &mut Canvas, of: &Canvas, at: [f32; 2], size: f32, opacity: f32, shine: Option<f32>) {
    if opacity <= 0.0 || size <= 0.0 || of.width == 0 || of.height == 0 {
        return;
    }
    let [w, h] = [of.width as f32, of.height as f32];
    let bounds = Rect::new(at[0], at[1], w * size, h * size).intersect(c.clip_rect());
    if bounds.w <= 0.0 || bounds.h <= 0.0 {
        return;
    }
    let texel = |x: i32, y: i32| -> [f32; 4] {
        if x < 0 || y < 0 || x >= of.width as i32 || y >= of.height as i32 {
            return [0.0; 4];
        }
        of.pixels[y as usize * of.width as usize + x as usize].map(f32::from)
    };
    let (x1, y1) = ((bounds.right().ceil() as u32).min(c.width), (bounds.bottom().ceil() as u32).min(c.height));
    for y in bounds.y.floor().max(0.0) as u32..y1 {
        let v = (y as f32 + 0.5 - at[1]) / size - 0.5;
        for x in bounds.x.floor().max(0.0) as u32..x1 {
            let u = (x as f32 + 0.5 - at[0]) / size - 0.5;
            let (fx, fy) = (u.floor(), v.floor());
            let (tx, ty) = (u - fx, v - fy);
            let (ix, iy) = (fx as i32, fy as i32);
            let [a, b, d, e] = [texel(ix, iy), texel(ix + 1, iy), texel(ix, iy + 1), texel(ix + 1, iy + 1)];
            let mut p: [f32; 4] =
                std::array::from_fn(|i| (a[i] * (1.0 - tx) + b[i] * tx) * (1.0 - ty) + (d[i] * (1.0 - tx) + e[i] * tx) * ty);
            if p[3] <= 0.4 {
                continue;
            }
            if let Some(run) = shine {
                let at = -0.35 + 1.7 * run;
                let light = (1.0 - (u / w + 0.35 * v / h - at).abs() / 0.16).max(0.0) * 0.9;
                for i in 0..3 {
                    p[i] += (p[3] - p[i]) * light;
                }
            }
            let pixel = &mut c.pixels[y as usize * c.width as usize + x as usize];
            let rest = 1.0 - p[3] / 255.0 * opacity;
            for i in 0..4 {
                pixel[i] = (p[i] * opacity + f32::from(pixel[i]) * rest + 0.5).min(255.0) as u8;
            }
        }
    }
}

/// A small white star of four points.
fn spark(c: &mut Canvas, [cx, cy]: [f32; 2], size: f32) {
    if size < 0.8 {
        return;
    }
    let from = [cx - size, cy - size].map(|v| v.floor().max(0.0) as u32);
    let to = [(cx + size).ceil() as u32, (cy + size).ceil() as u32];
    for y in from[1]..to[1].min(c.height) {
        for x in from[0]..to[0].min(c.width) {
            let [dx, dy] = [(x as f32 + 0.5 - cx).abs() / size, (y as f32 + 0.5 - cy).abs() / size];
            let light = ((1.0 - dx.sqrt() - dy.sqrt()) * 2.4).clamp(0.0, 1.0);
            c.blend_pixel(x, y, [255; 3], light);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::theme::OverlayPalette;

    fn themed(preset: &str) -> &'static GlassTheme {
        Box::leak(Box::new(GlassTheme::from_palette(OverlayPalette::from_preset(preset).unwrap())))
    }

    fn notice() -> Notice {
        Notice {
            heading: "Trophy unlocked".into(),
            name: "Like paradise".into(),
            about: "Complete the mission “Big Catch”.".into(),
            worth: "5".into(),
            unit: "G".into(),
            rich: false,
        }
    }

    fn covered(pixels: &[[u8; 4]]) -> usize {
        pixels.iter().filter(|p| p[3] > 200).count()
    }

    #[test]
    fn it_drops_in_opens_stands_still_and_goes() {
        let show = Show::themed(&notice(), 1.0, Look::of("", ""), themed("sunset"));
        let (size, first) = show.paint(0.0);
        assert!(first.iter().all(|p| *p == [0; 4]), "nothing yet");
        let (_, cup) = show.paint(0.33);
        let (_, open) = show.paint(2.0);
        assert!(covered(&open) > 3 * covered(&cup) && covered(&cup) > 4000);
        assert_eq!(Show::still(2.0), Some(LASTS - CLOSES));
        assert_eq!(open, show.paint(4.0).1, "nothing moves in between");
        assert!(Show::still(1.0).is_none() && Show::still(LASTS - 0.3).is_none());
        let (last, gone) = show.paint(LASTS);
        assert!(last == size && gone.iter().all(|p| *p == [0; 4]));
        // Premultiplied: no colour is more than what it covers.
        for t in [0.2, 0.5, 0.9, 1.1, 2.0, 4.8] {
            assert!(show.paint(t).1.iter().all(|p| p[..3].iter().all(|&v| v <= p[3].saturating_add(1))), "{t}");
        }
    }

    #[test]
    fn the_card_fits_its_words_and_no_more() {
        let width = |n: &Notice| Show::themed(n, 1.0, Look::of("", ""), themed("sunset")).full_w;
        let mut long = notice();
        long.about = "Rob 3 stores in a row with your partner without losing your wanted level, and then some more.".into();
        assert!(width(&notice()) < width(&long) && width(&long) <= MOST_W);
        let mut wordless = notice();
        (wordless.about, wordless.unit) = (String::new(), String::new());
        assert!(width(&wordless) >= LEAST_W);
        for scale in [0.75, 1.0, 4.0 / 3.0, 1.75] {
            let show = Show::themed(&long, scale, Look::of("", ""), themed("sunset"));
            let ([w, h], pixels) = show.paint(2.0);
            assert_eq!(pixels.len(), (w * h) as usize);
            assert!(w as f32 <= 1280.0 * scale);
        }
    }

    #[test]
    fn it_lies_and_opens_where_the_player_wants_it() {
        let (picture, size) = ([1920, 1080], [600, 134]);
        let at = |place, others: &[[u32; 4]]| Look::of("", place).at(picture, size, others).unwrap();
        for (place, x, y) in [
            ("", 660, 0),
            ("top", 660, 0),
            ("top-left", 0, 0),
            ("top-right", 1320, 0),
            ("bottom-left", 0, 946),
            ("bottom", 660, 946),
            ("bottom-right", 1320, 946),
        ] {
            assert_eq!(at(place, &[]), [x, y], "{place}");
        }
        // Next to what is there, one after the other; over what is too large for that.
        let (bar, alert) = ([800, 16, 320, 60], [700, 90, 500, 50]);
        assert_eq!(at("", &[alert, bar]), [660, 140]);
        assert_eq!(at("top-left", &[bar, alert, [16, 16, 420, 300]]), [0, 316]);
        assert_eq!(at("top-left", &[[16, 16, 420, 700]]), [0, 0]);
        assert_eq!(at("bottom", &[bar, [800, 1000, 320, 60]]), [660, 866]);
        assert_eq!(Look::of("", "").at([500, 1080], size, &[]), None);

        // The closed card stands at its side, and the open one fits as it does elsewhere.
        let edges = |place, t| {
            let show = Show::themed(&notice(), 1.0, Look::of("", place), themed("sunset"));
            let ([w, h], pixels) = show.paint(t);
            let seen = |x: u32| (0..h).any(|y| pixels[(y * w + x) as usize][3] > 230);
            let (first, last) = ((0..w).find(|&x| seen(x)).unwrap(), (0..w).rfind(|&x| seen(x)).unwrap());
            (first, w - 1 - last)
        };
        for place in ["top-left", "", "top-right", "bottom-left", "bottom", "bottom-right"] {
            let (left, right) = edges(place, 2.0);
            assert!((25..35).contains(&left) && (25..35).contains(&right), "{place}: {left} {right}");
            let (left, right) = edges(place, 0.3);
            assert_eq!((left < 40, right < 40), (place.ends_with("left"), place.ends_with("right")), "{place}: {left} {right}");
        }
        let sizes = ["small", "", "large"].map(|size| Look::of(size, "").size);
        assert!(sizes[0] < sizes[1] && sizes[1] < sizes[2]);
    }

    /// `TROPHY_FRAMES=<folder>` writes the notice as it is painted, in every
    /// theme, to look at it: `<theme>-<n>.rgba` with its size in the name.
    #[test]
    fn pictures_to_look_at() {
        let Ok(folder) = std::env::var("TROPHY_FRAMES") else { return };
        let mut rich = notice();
        rich.name = "Know when to quit".into();
        rich.about = "Finish the last story mission.".into();
        (rich.worth, rich.rich) = ("50".into(), true);
        for (name, preset, notice, every) in [
            ("sunset", "sunset", notice(), 1),
            ("gold", "sunset", rich, 1),
            ("ember", "ember", notice(), 0),
            ("ink", "ink", notice(), 0),
            ("paper", "paper", notice(), 0),
        ] {
            let began = std::time::Instant::now();
            let show = Show::themed(&notice, 4.0 / 3.0 * Look::of("", "").size, Look::of("", ""), themed(preset));
            println!("{name}: made ready in {:?}", began.elapsed());
            let frames = if every == 0 { vec![120] } else { (0..=(LASTS * 60.0) as u32).collect() };
            let began = std::time::Instant::now();
            for &n in &frames {
                let ([w, h], pixels) = show.paint(n as f32 / 60.0);
                std::fs::write(format!("{folder}/{name}-{n:03}-{w}x{h}.rgba"), pixels.as_flattened()).unwrap();
            }
            println!("{name}: {} frames in {:?}", frames.len(), began.elapsed());
        }
    }
}
