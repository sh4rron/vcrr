//! The settings menu's look, as a dark system window: the menu's tabs in a
//! sidebar on the left, the rows of the tab in rounded groups in the
//! middle (the row picked in blue, switches and values at their right), what
//! the row picked does on the right, and the buttons at the foot in the
//! keys or pad symbols of the device used last. The rows, their values and
//! what changing them does are the menu's (`super::menu`); this file says
//! which tab and section a row is in and how it all looks.
//!
//! Painted on the processor with GDI (Segoe UI Variable) into a picture the
//! size of the output only when something changes, and blended over the
//! game by each pixel's alpha (`vcrr_gpu::overlay`): the window 20%
//! see-through, the game around it dimmed, the text and the controls solid.
//! The layout is that of a 1920 x 1080 reference, scaled and kept in a 16:9
//! area in the middle. M switches to the classic panel; if the picture
//! cannot be painted the classic panel is shown instead.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Arc;

use vcrr_game::settings::{Page, When};

use crate::modules::gameinput::mouse;

use super::State;
use super::menu::{self, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, RESET, RESET_ALL, RIGHT, UP};

/// Where the cursor is in the new look.
#[derive(Default)]
pub(super) struct Place {
    tab: usize,
    /// Per tab: the row picked (an index into the tab's rows).
    row: Vec<usize>,
    /// Per tab, the list's vertical offset in the 1920 × 1080 reference layout.
    scroll: Vec<f32>,
    /// Asking whether to reset the tab's options to their defaults.
    ask_reset: bool,
    /// Choosing a value of the row from its list (Enter opened it): the
    /// value the cursor is on.
    pub(super) choosing: Option<usize>,
    /// The last input came from a pad: its buttons are shown at the foot.
    pub(super) pad: bool,
    /// That pad is a PlayStation one: its symbols are shown.
    pub(super) ps: bool,
}

/// A row of a tab: an option (an index into the state's) or the menu's style.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Item {
    Opt(usize),
    Style,
    Console,
    See,
    /// The size of the new look's text.
    Text,
    /// NVIDIA's shader heap.
    Heap,
    /// One of `super::extra::STARTS`.
    Start(usize),
    /// Writes every F10 setting to a shareable `.ini` (`super::share`).
    Export,
    /// Reads such a file, chosen in a dialog, and applies it.
    Import,
    /// The recommended settings for this PC, reviewed before anything changes
    /// (`super::recommend`).
    Recommend,
    /// Starts the game again (two presses).
    Restart,
    /// Keyboard driving.
    KeyboardDriving,
}

struct Section {
    title: &'static str,
    items: Vec<Item>,
}

struct Tab {
    name: &'static str,
    sections: Vec<Section>,
}

/// The tested options' places: tab, then its sections and their keys. A
/// key that is not an option is passed over; `*style` is the menu's style.
const LAYOUT: &[(&str, &[(&str, &[&str])])] = &[
    (
        "look.tab.display",
        &[
            ("look.section.output", &["*console", "+display_mode", "resolution", "frame_rate", "sync_interval"]),
            ("look.section.image", &["gamma", "exposure"]),
            ("look.section.hdr", &["hdr_tonemap", "hdr_peak_nits", "hdr_game_nits", "hdr_vignette", "hdr_black_floor", "hdr_exposure", "hdr_highlights", "hdr_shadows", "hdr_contrast", "hdr_saturation", "hdr_highlight_saturation", "hdr_blowout", "hdr_hue_correction", "hdr_grade_strength", "hdr_white_clip", "hdr_gamma_correction", "hdr_hue_processor", "hdr_per_channel", "hdr_blowout_restoration", "hdr_saturation_correction", "hdr_grade_hue_correction", "hdr_renodx_upgrade", "hdr_dither"]),
            ("look.section.effects", &["vignette", "film_grain", "lens_flares", "night_windows", "+depth_of_field"]),
            ("look.section.fov", &["fov_third_on_foot", "fov_third_vehicle", "fov_first_on_foot", "fov_first_vehicle"]),
            ("look.section.language", &["language"]),
            ("look.section.weather", &["weather_fix"]),
            ("look.section.output", &["+stretch"]),
            ("look.section.menu", &["*style", "*see", "*text", "*export", "*import", "*recommend", "*restart"]),
        ],
    ),
    (
        "look.tab.controls",
        &[
            ("look.section.mouse", &["+sensitivity", "+invert_y", "+wheel_invert"]),
            ("look.section.camera", &["first_person", "+vehicle_auto_center"]),
            ("look.section.vehicle", &["*keyboard_driving"]),
            ("look.section.pad", &["+controls", "+prompts", "+ds_triggers", "+ds_trigger_strength", "+ds_lightbar", "+ds_haptics", "+haptics_gain"]),
        ],
    ),
    (
        "look.tab.hud",
        &[
            ("look.section.indicators", &["+advisor"]),
            (
                "look.section.panels",
                &["+panel_shown", "+perf_overlay", "+panel_corner", "+panel_scale", "+panel_opacity", "+panel_color"],
            ),
            ("look.section.panel_small", &["+panel_small_detail"]),
        ],
    ),
    (
        "look.tab.memory",
        &[("look.section.memory", &["+stream_budget", "+card_budget", "*heap", "nvapi_cvv"])],
    ),
    (
        "look.tab.upscaling",
        &[
            ("look.section.upscaler", &["upscaler", "scaling_mode", "upscaler_mode", "dlss_preset", "upscaler_sharpening"]),
            ("look.section.detail", &["taa", "texture_detail", "+graphics_preset"]),
        ],
    ),
    (
        "look.tab.frames",
        &[
            ("look.section.generation", &["frame_generation", "frame_generator", "+fg_backend"]),
            ("look.section.compat", &["+mfg_unlocker"]),
            ("look.section.latency", &["reflex"]),
            ("look.section.blur", &["motion_blur", "motion_blur_limit", "motion_blur_scale"]),
        ],
    ),
];

/// The untested options' tabs, by their keys.
const UNTESTED_TABS: [&str; 4] = ["look.tab.quality", "look.tab.shadows", "look.tab.textures", "look.tab.water"];

/// The menu tab (a message key) whose sections name `key`, if the layout names it.
pub(super) fn layout_tab(key: &str) -> Option<&'static str> {
    LAYOUT.iter().find(|(_, sections)| sections.iter().any(|(_, keys)| keys.contains(&key))).map(|(name, _)| *name)
}

/// The tab an untested settings-file option shows in.
pub(super) fn untested_tab_name(key: &str) -> &'static str {
    UNTESTED_TABS[untested_tab(key)]
}

/// The tab whose "Other" section holds tested options the layout does not name.
pub(super) const OTHER_TAB: &str = LAYOUT[0].0;

fn untested_tab(key: &str) -> usize {
    if key.contains("shadow") || key.starts_with("rt_") {
        1
    } else if key.starts_with("water") || key.starts_with("volumetrics") {
        3
    } else if key.starts_with("tex_")
        || key.contains("lod")
        || key.contains("texture")
        || key.contains("mip")
        || key.contains("cull")
        || key.contains("decoration")
        || key == "object_detail_distance"
    {
        2
    } else {
        0
    }
}

/// The tabs with the options there are, every option in one of them.
fn tabs(s: &State) -> Vec<Tab> {
    let find = |key: &str| s.opts.iter().position(|o| o.def.key == key);
    let mut placed = vec![false; s.opts.len()];
    let mut tabs: Vec<Tab> = LAYOUT
        .iter()
        .map(|(name, sections)| Tab {
            name,
            sections: sections
                .iter()
                .map(|(title, keys)| Section {
                    title,
                    items: keys
                        .iter()
                        .filter_map(|&k| {
                            if k == "*style" {
                                return Some(Item::Style);
                            }
                            if k == "*see" {
                                return Some(Item::See);
                            }
                            if k == "*text" {
                                return Some(Item::Text);
                            }
                            if k == "*heap" {
                                return Some(Item::Heap);
                            }
                            if k == "*recommend" {
                                return Some(Item::Recommend);
                            }
                            if k == "*restart" {
                                return Some(Item::Restart);
                            }
                            if k == "*export" {
                                return Some(Item::Export);
                            }
                            if k == "*import" {
                                return Some(Item::Import);
                            }
                            if k == "*keyboard_driving" {
                                return Some(Item::KeyboardDriving);
                            }
                            if let Some(key) = k.strip_prefix('+') {
                                return super::extra::start(key).map(Item::Start);
                            }
                            if k == "*console" {
                                return Some(Item::Console);
                            }
                            let o = find(k).filter(|&o| s.opts[o].def.page == Page::Picture)?;
                            placed[o] = true;
                            Some(Item::Opt(o))
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect();
    // Tested options this layout does not name: under "Other" in the first tab.
    let other: Vec<Item> = (0..s.opts.len())
        .filter(|&o| !placed[o] && s.opts[o].def.page == Page::Picture)
        .map(Item::Opt)
        .collect();
    tabs[0].sections.push(Section { title: "look.section.other", items: other });
    let mut untested: Vec<Vec<Item>> = vec![Vec::new(); UNTESTED_TABS.len()];
    for (o, opt) in s.opts.iter().enumerate() {
        if opt.def.page == Page::Untested {
            untested[untested_tab(opt.def.key)].push(Item::Opt(o));
        }
    }
    for (name, items) in UNTESTED_TABS.iter().zip(untested) {
        tabs.push(Tab { name, sections: vec![Section { title: "look.section.untested", items }] });
    }
    for t in &mut tabs {
        t.sections.retain(|s| !s.items.is_empty());
    }
    tabs.retain(|t| !t.sections.is_empty());
    tabs
}

fn rows(tab: &Tab) -> Vec<Item> {
    tab.sections.iter().flat_map(|s| s.items.iter().copied()).collect()
}

fn t(key: &str) -> &str {
    vcrr_core::i18n::text(key)
}

/// The new look's share of a press: `act`, the actions pressed or repeating.
/// How many values a row has and the index of the one it has, in the order
/// the help lists them; none for a row whose value is not chosen here.
fn values_of(s: &State, item: &Item) -> Option<(usize, usize)> {
    match *item {
        Item::Opt(o) if s.opts[o].env.is_none() => Some((s.opts[o].def.choices.len() + 1, menu::index(s.opts[o].wanted))),
        Item::Style => Some((2, usize::from(menu::classic(s)))),
        Item::Text => Some((TEXTS.len(), TEXTS.iter().position(|t| t.0 == text_size(s).0).unwrap_or(0))),
        Item::Heap => {
            let now = super::extra::asked().or(super::extra::heap().flatten());
            Some((super::extra::HEAPS.len(), super::extra::HEAPS.iter().position(|&mb| Some(mb) == now).unwrap_or(0)))
        }
        Item::Start(i) if !super::extra::fixed(i) => Some((super::extra::STARTS[i].values.len(), super::extra::current(s, i))),
        Item::See => Some((menu::SEES.len(), menu::SEES.iter().position(|&v| v == menu::see(s)).unwrap_or(0))),
        Item::Console if !menu::console_fixed() => Some((2, usize::from(menu::series_s(s)))),
        Item::KeyboardDriving => Some((2, usize::from(mouse::keyboard_driving_wanted()))),
        _ => None,
    }
}

/// The row given its value `to`, an index as [`values_of`] counts.
fn set_to(s: &mut State, item: Item, to: usize) {
    match item {
        Item::Opt(o) => {
            if menu::index(s.opts[o].wanted) != to {
                menu::change(s, o, menu::pick(to));
            }
        }
        Item::Style => {
            if (to == 1) != menu::classic(s) {
                menu::switch_style(s);
            }
        }
        Item::Text => menu::set_value(s, "text", (to != 0).then_some(TEXTS[to].0)),
        Item::Heap => {
            let mb = super::extra::HEAPS[to];
            let now = super::extra::asked().or(super::extra::heap().flatten());
            if Some(mb) != now && !super::extra::set_heap(mb) {
                s.menu.note = Some(t("look.heap.refused").to_owned());
            }
        }
        Item::Start(i) => {
            if super::extra::current(s, i) != to {
                super::extra::set(s, i, to);
            }
        }
        Item::See => menu::set_see(s, menu::SEES[to]),
        Item::Console => {
            if (to == 1) != menu::series_s(s) {
                menu::switch_console(s);
            }
        }
        Item::KeyboardDriving => menu::set_keyboard_driving(s, to != 0),
        Item::Restart | Item::Export | Item::Import | Item::Recommend => {}
    }
}

/// The new look's share of a press: `act`, the actions pressed or repeating.
pub(super) fn act_on(s: &mut State, act: u32) {
    let tabs = tabs(s);
    let n = tabs.len();
    s.menu.look.row.resize(n, 0);
    s.menu.look.tab = s.menu.look.tab.min(n - 1);
    let tab = s.menu.look.tab;
    let list = rows(&tabs[tab]);
    let at = s.menu.look.row[tab].min(list.len().saturating_sub(1));
    let armed = s.menu.note.as_deref() == Some(t("look.restart.again"));
    s.menu.note = None;
    // Reset the tab? Yes or no, nothing else.
    if s.menu.look.ask_reset {
        if act & CONFIRM != 0 {
            for item in &list {
                if let Item::Opt(o) = *item
                    && s.opts[o].env.is_none()
                {
                    menu::change(s, o, None);
                }
            }
            s.menu.look.ask_reset = false;
        } else if act & BACK != 0 {
            s.menu.look.ask_reset = false;
        }
        return;
    }
    // Choosing from the row's list: up and down move, Enter takes, back leaves.
    if let Some(k) = s.menu.look.choosing {
        let Some((n, _)) = list.get(at).and_then(|i| values_of(s, i)) else {
            s.menu.look.choosing = None;
            return;
        };
        if act & UP != 0 {
            s.menu.look.choosing = Some((k + n - 1) % n);
        } else if act & DOWN != 0 {
            s.menu.look.choosing = Some((k + 1) % n);
        } else if act & CONFIRM != 0 {
            s.menu.look.choosing = None;
            set_to(s, list[at], k);
        } else if act & BACK != 0 {
            s.menu.look.choosing = None;
        }
        return;
    }
    if act & UP != 0 {
        s.menu.look.row[tab] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.look.row[tab] = (at + 1) % list.len();
    } else if act & PREV_PAGE != 0 {
        s.menu.look.tab = (tab + n - 1) % n;
    } else if act & NEXT_PAGE != 0 {
        s.menu.look.tab = (tab + 1) % n;
    } else if act & RESET_ALL != 0 {
        s.menu.look.ask_reset = true;
    } else if act & CONFIRM != 0
        && let Some((n, now)) = list.get(at).and_then(|i| values_of(s, i))
        && n > 2
    {
        s.menu.look.choosing = Some(now);
    } else if act & (LEFT | RIGHT | CONFIRM | RESET) != 0 {
        let back = act & LEFT != 0;
        match list.get(at) {
            Some(Item::Export) => {
                if act & CONFIRM != 0 {
                    s.menu.note = Some(super::share::export(s));
                }
            }
            Some(Item::Import) => {
                if act & CONFIRM != 0 {
                    s.menu.note = Some(super::share::start_import(s));
                }
            }
            Some(Item::Recommend) => {
                if act & CONFIRM != 0 {
                    super::recommend::open(s, false);
                }
            }
            Some(Item::Restart) => {
                if act & CONFIRM != 0 {
                    if !armed {
                        s.menu.note = Some(t("look.restart.again").to_owned());
                    } else if !super::extra::restart() {
                        s.menu.note = Some(t("look.restart.failed").to_owned());
                    }
                }
            }
            Some(Item::Style) => {
                if act & RESET == 0 || menu::classic(s) {
                    menu::switch_style(s);
                }
            }
            Some(Item::Text) => {
                let now = TEXTS.iter().position(|t| t.0 == text_size(s).0).unwrap_or(0);
                let n = TEXTS.len();
                let to = if act & RESET != 0 { 0 } else if back { (now + n - 1) % n } else { (now + 1) % n };
                menu::set_value(s, "text", (to != 0).then_some(TEXTS[to].0));
            }
            Some(Item::Heap) => {
                if act & RESET == 0 {
                    let now = super::extra::asked().or(super::extra::heap().flatten());
                    let to = match now {
                        Some(1024) if !back => 2048,
                        Some(2048) if back => 1024,
                        Some(mb @ (1024 | 2048)) => mb,
                        _ => if back { 2048 } else { 1024 },
                    };
                    if Some(to) != now && !super::extra::set_heap(to) {
                        s.menu.note = Some(t("look.heap.refused").to_owned());
                    }
                }
            }
            Some(&Item::Start(i)) if super::extra::STARTS[i].key == "graphics_preset" => {
                if act & CONFIRM != 0 {
                    super::extra::toggle_performance_preset(s);
                } else if act & RIGHT != 0 {
                    super::extra::apply_performance_preset(s);
                } else if act & (RESET | LEFT) != 0 {
                    super::extra::restore_performance_preset(s);
                }
            }
            Some(&Item::Start(i)) if super::extra::fixed(i) => {
                s.menu.note = Some(t("look.start.fixed").to_owned());
            }
            Some(&Item::Start(i)) => {
                let n = super::extra::STARTS[i].values.len();
                let now = super::extra::current(s, i);
                let to = if act & RESET != 0 { 0 } else if back { (now + n - 1) % n } else { (now + 1) % n };
                super::extra::set(s, i, to);
            }
            Some(Item::See) => {
                let now = menu::SEES.iter().position(|&v| v == menu::see(s)).unwrap_or(2);
                let count = menu::SEES.len();
                let to = if act & RESET != 0 {
                    menu::SEE_DEFAULT
                } else {
                    menu::SEES[if back { (now + count - 1) % count } else { (now + 1) % count }]
                };
                menu::set_see(s, to);
            }
            Some(Item::Console) if menu::console_fixed() => {
                s.menu.note = Some(t("look.console.cli").to_owned());
            }
            Some(Item::Console) => {
                if act & RESET == 0 || menu::series_s(s) {
                    menu::switch_console(s);
                }
            }
            Some(Item::KeyboardDriving) => {
                let now = usize::from(mouse::keyboard_driving_wanted());
                let to = if act & RESET != 0 { 0 } else { 1 - now };
                if to != now {
                    menu::set_keyboard_driving(s, to != 0);
                }
            }
            Some(&Item::Opt(o)) => match s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
                Some(var) => s.menu.note = Some(vcrr_core::i18n::format("menu.note.fixed_by_env", &[&var])),
                None if act & RESET != 0 => menu::change(s, o, None),
                None => {
                    let count = s.opts[o].def.choices.len() + 1;
                    let now = menu::index(s.opts[o].wanted);
                    let next = if back { (now + count - 1) % count } else { (now + 1) % count };
                    menu::change(s, o, menu::pick(next));
                }
            },
            None => {}
        }
    } else if act & BACK != 0 {
        menu::close(s);
    }
}

/// A row's control at the right of the list.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Control {
    /// Off or on, as a switch.
    Switch(bool),
    /// One of a list: the value, its place ("2 / 5") and both arrows.
    Choice,
}

/// A line of the list as it is laid out.
#[derive(Clone)]
enum Line {
    Heading(String),
    Row { label: String, value: String, values: Vec<String>, control: Control, dim: bool, pending: bool },
}

// The list's room in the reference layout, and its rows: 60 high, a section's
// name 46 high with 22 above it (but the first).
const LIST_TOP: f32 = 140.0;
const LIST_BOTTOM: f32 = 930.0;
const ROW_H: f32 = 60.0;
const HEAD_H: f32 = 46.0;
const HEAD_GAP: f32 = 22.0;

#[derive(Clone)]
struct ListLayout {
    bounds: Vec<(f32, f32)>,
    scroll: f32,
}

impl ListLayout {
    fn new(lines: &[Line], picked: usize, previous: f32) -> Self {
        let mut y = LIST_TOP;
        let mut bounds = Vec::with_capacity(lines.len());
        for (i, line) in lines.iter().enumerate() {
            let tall = if matches!(line, Line::Heading(_)) {
                if i > 0 {
                    y += HEAD_GAP;
                }
                HEAD_H
            } else {
                ROW_H
            };
            bounds.push((y, y + tall));
            y += tall;
        }
        let mut scroll = previous.clamp(0.0, (y - LIST_BOTTOM).max(0.0));
        if let Some(&(start, end)) = bounds.get(picked) {
            // Keep a section heading with its first row when scrolling back up.
            let start = if picked > 0 && matches!(lines[picked - 1], Line::Heading(_)) {
                bounds[picked - 1].0
            } else {
                start
            };
            scroll = scroll.clamp(end - LIST_BOTTOM, start - LIST_TOP);
        }
        Self { bounds, scroll }
    }
}

/// What the picture shows, read from the state under its lock, so that the
/// painting (at the present) needs nothing of it.
#[derive(Clone)]
struct View {
    chinese: bool,
    title: String,
    tabs: Vec<String>,
    tab: usize,
    lines: Vec<Line>,
    layout: ListLayout,
    picked: usize,
    help_title: String,
    help_text: String,
    options: Vec<(String, bool)>,
    /// The option the cursor is on while a value is chosen from the list.
    pub(super) choosing: Option<usize>,
    notes: Vec<String>,
    foot_note: Option<String>,
    pad: bool,
    /// The pad is a PlayStation one.
    ps: bool,
    ask_reset: bool,
    see: u8,
    /// The text's own scale (letters and button prompts, not the layout).
    text: f32,
    words: Words,
}

/// The look's own words in the language shown.
#[derive(Clone)]
struct Words {
    options: String,
    buttons: [(String, char); 5],
    reset_title: String,
    reset_text: String,
    yes: String,
    no: String,
}

/// The look's casing: as the words are written (the old look's capitals are gone).
fn upper(text: &str, _chinese: bool) -> String {
    text.to_owned()
}

/// The sizes of the new look's text: kept value, message key, scale.
const TEXTS: [(&str, &str, f32); 4] =
    [("small", "look.text.small", 1.0), ("medium", "look.text.medium", 1.12), ("large", "look.text.large", 1.25), ("xlarge", "look.text.xlarge", 1.4)];

fn text_size(s: &State) -> (&'static str, &'static str, f32) {
    let kept = menu::value(s, "text");
    TEXTS.iter().copied().find(|t| Some(t.0) == kept.as_deref()).unwrap_or(TEXTS[0])
}

/// The text size kept in the menu's file, by its name (`small` when none).
pub(super) fn text_name(s: &State) -> &'static str {
    text_size(s).0
}

/// The names of the text sizes, the default first.
pub(super) fn text_names() -> Vec<&'static str> {
    TEXTS.iter().map(|t| t.0).collect()
}

fn heap_name(mb: Option<u32>) -> String {
    match mb {
        Some(mb) => format!("{mb} MiB"),
        None => format!("512 MiB ({})", t("look.heap.driver_default")),
    }
}

fn console_name(series_s: bool) -> &'static str {
    if series_s { "Xbox Series S" } else { "Xbox Series X" }
}

fn view(s: &mut State) -> View {
    let chinese = vcrr_core::i18n::language().starts_with("zh");
    let tabs = tabs(s);
    let tab = s.menu.look.tab.min(tabs.len() - 1);
    let list = rows(&tabs[tab]);
    let at = s.menu.look.row.get(tab).copied().unwrap_or(0).min(list.len().saturating_sub(1));
    let style_words = [t("look.menu_style.new").to_owned(), t("look.menu_style.classic").to_owned()];
    let console_words = [console_name(false).to_owned(), console_name(true).to_owned()];
    let mut lines = Vec::new();
    let mut picked = 0;
    let mut n = 0;
    let mut pending_any = false;
    for section in &tabs[tab].sections {
        lines.push(Line::Heading(upper(t(section.title), chinese)));
        for item in &section.items {
            if n == at {
                picked = lines.len();
            }
            n += 1;
            lines.push(match *item {
                Item::Style => Line::Row {
                    label: t("look.menu_style.label").to_owned(),
                    value: style_words[usize::from(menu::classic(s))].clone(),
                    values: style_words.to_vec(),
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Export => Line::Row {
                    label: t("look.share.export.label").to_owned(),
                    value: t("look.share.export.value").to_owned(),
                    values: vec![t("look.share.export.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Import => Line::Row {
                    label: t("look.share.import.label").to_owned(),
                    value: t("look.share.import.value").to_owned(),
                    values: vec![t("look.share.import.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Recommend => Line::Row {
                    label: t("recommend.row.label").to_owned(),
                    value: t("recommend.row.value").to_owned(),
                    values: vec![t("recommend.row.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Restart => Line::Row {
                    label: t("look.restart.label").to_owned(),
                    value: t("look.restart.value").to_owned(),
                    values: vec![t("look.restart.value").to_owned()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::KeyboardDriving => {
                    let on = mouse::keyboard_driving_wanted();
                    // (Never pending a restart: it applies at once, or this build does not have it.)
                    Line::Row {
                        label: t("controls.keyboard_driving.label").to_owned(),
                        value: t(if on { "menu.choice.on" } else { "menu.choice.off" }).to_owned(),
                        values: vec![t("menu.choice.off").to_owned(), t("menu.choice.on").to_owned()],
                        control: Control::Switch(on),
                        dim: false,
                        pending: false,
                    }
                }
                Item::Text => Line::Row {
                    label: t("look.text.label").to_owned(),
                    value: t(text_size(s).1).to_owned(),
                    values: TEXTS.iter().map(|x| t(x.1).to_owned()).collect(),
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Heap => {
                    let read = super::extra::heap();
                    let pending = super::extra::asked().is_some_and(|a| Some(Some(a)) != read);
                    pending_any |= pending;
                    let shown = super::extra::asked().map(Some).or(read);
                    Line::Row {
                        label: t("look.heap.label").to_owned(),
                        value: shown.map_or_else(|| t("look.heap.unknown").to_owned(), heap_name),
                        values: super::extra::HEAPS.iter().map(|&mb| heap_name(Some(mb))).collect(),
                        control: Control::Choice,
                        dim: read.is_none(),
                        pending,
                    }
                }
                Item::Start(i) => {
                    let o = &super::extra::STARTS[i];
                    let at = super::extra::current(s, i);
                    let fixed = super::extra::fixed(i);
                    let values: Vec<String> = o.values.iter().map(|v| super::extra::name(v.1).to_owned()).collect();
                    let off_on = o.values.len() == 2 && o.values.iter().all(|v| v.1.starts_with("menu.choice.o"));
                    Line::Row {
                        label: t(&format!("look.start.{}.label", o.key)).to_owned(),
                        value: values[at].clone(),
                        control: if off_on { Control::Switch(matches!(o.values[at].0, "1" | "on")) } else { Control::Choice },
                        values,
                        dim: fixed,
                        pending: false,
                    }
                }
                Item::See => Line::Row {
                    label: t("look.see.label").to_owned(),
                    value: format!("{} %", menu::see(s)),
                    values: menu::SEES.iter().map(|v| format!("{v} %")).collect(),
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Console => {
                    let chosen = menu::series_s(s);
                    let running = crate::console::current() == crate::console::Console::SeriesS;
                    let pending = !menu::console_fixed() && chosen != running;
                    pending_any |= pending;
                    Line::Row {
                        label: t("look.console.label").to_owned(),
                        value: console_words[usize::from(chosen)].clone(),
                        values: console_words.to_vec(),
                        control: Control::Choice,
                        dim: menu::console_fixed(),
                        pending,
                    }
                }
                Item::Opt(o) => {
                    let opt = &s.opts[o];
                    let label = menu::setting_label(opt.def).to_owned();
                    match &opt.env {
                        Some((text, _)) => Line::Row {
                            label,
                            value: text.clone(),
                            values: vec![text.clone()],
                            control: Control::Choice,
                            dim: true,
                            pending: false,
                        },
                        None => {
                            let values: Vec<String> = std::iter::once(opt.display_text(None))
                                .chain((0..opt.def.choices.len()).map(|i| opt.display_text(Some(i))))
                                .collect();
                            let texts: Vec<&str> = opt.def.choices.iter().map(|c| c.text).collect();
                            let control = match opt.wanted {
                                Some(i) if texts == ["off", "on"] => Control::Switch(i == 1),
                                _ => Control::Choice,
                            };
                            let pending = opt.wanted != opt.running && matches!(opt.when(s.live), When::Start(_));
                            pending_any |= pending;
                            let values: Vec<String> = values.into_iter().enumerate().map(|(j, v)| with_size(s, opt, j.checked_sub(1), v)).collect();
                            let value = with_size(s, opt, opt.wanted, opt.display_text(opt.wanted));
                            Line::Row { label, value, values, control, dim: unused(s, opt), pending }
                        }
                    }
                }
            });
        }
    }
    let (help_title, help_text, options, mut notes) = match list.get(at) {
        Some(Item::Style) => (
            t("look.menu_style.label").to_owned(),
            t("look.menu_style.about").to_owned(),
            vec![(style_words[0].clone(), !menu::classic(s)), (style_words[1].clone(), menu::classic(s))],
            Vec::new(),
        ),
        Some(Item::Export) => (
            t("look.share.export.label").to_owned(),
            vcrr_core::i18n::format("look.share.export.about", &[&super::share::FILE_NAME]),
            Vec::new(),
            vec![t("look.share.effect").to_owned()],
        ),
        Some(Item::Import) => (
            t("look.share.import.label").to_owned(),
            t("look.share.import.about").to_owned(),
            Vec::new(),
            vec![t("look.share.effect").to_owned()],
        ),
        Some(Item::Recommend) => (
            t("recommend.row.label").to_owned(),
            t("recommend.row.about").to_owned(),
            Vec::new(),
            Vec::new(),
        ),
        Some(Item::Restart) => (
            t("look.restart.label").to_owned(),
            t("look.restart.about").to_owned(),
            Vec::new(),
            Vec::new(),
        ),
        Some(Item::KeyboardDriving) => (
            t("controls.keyboard_driving.label").to_owned(),
            t("controls.about.keyboard_driving").to_owned(),
            vec![
                (t("menu.choice.off").to_owned(), !mouse::keyboard_driving_wanted()),
                (t("menu.choice.on").to_owned(), mouse::keyboard_driving_wanted()),
            ],
            Vec::new(),
        ),
        Some(Item::Text) => (
            t("look.text.label").to_owned(),
            t("look.text.about").to_owned(),
            TEXTS.iter().map(|x| (t(x.1).to_owned(), x.0 == text_size(s).0)).collect(),
            Vec::new(),
        ),
        Some(Item::Heap) => {
            let read = super::extra::heap();
            let mut notes = vec![t("look.heap.admin").to_owned()];
            if read.is_none() {
                notes.push(t("look.heap.unknown").to_owned());
            }
            if let Some(a) = super::extra::asked() {
                notes.push(format!("\t{}", vcrr_core::i18n::format("look.heap.asked", &[&heap_name(Some(a))])));
            }
            (
                t("look.heap.label").to_owned(),
                t("look.heap.about").to_owned(),
                super::extra::HEAPS.iter().map(|&mb| (heap_name(Some(mb)), read == Some(Some(mb)))).collect(),
                notes,
            )
        }
        Some(&Item::Start(i)) => {
            let o = &super::extra::STARTS[i];
            let at = super::extra::current(s, i);
            let mut notes = if matches!(
                o.key,
                "display_mode"
                    | "depth_of_field"
                    | "graphics_preset"
                    | "ds_trigger_strength"
                    | "ds_lightbar"
                    | "haptics_gain"
                    | "sensitivity"
                    | "invert_y"
                    | "wheel_invert"
            ) || o.key.starts_with("panel_")
                || (o.key == "ds_haptics" && crate::modules::gameinput::dualsense_haptics_live())
                || (o.key == "vehicle_auto_center" && crate::vehicle::auto_center_hook_active())
            {
                Vec::new()
            } else {
                vec![t("look.console.next").to_owned()]
            };
            if super::extra::fixed(i) {
                notes.push(vcrr_core::i18n::format("look.start.fixed_by", &[&o.first.unwrap_or("")]));
            }
            (
                t(&format!("look.start.{}.label", o.key)).to_owned(),
                t(&format!("look.start.{}.about", o.key)).to_owned(),
                o.values.iter().enumerate().map(|(j, v)| (super::extra::name(v.1).to_owned(), j == at)).collect(),
                notes,
            )
        }
        Some(Item::See) => (
            t("look.see.label").to_owned(),
            t("look.see.about").to_owned(),
            menu::SEES.iter().map(|&v| (format!("{v} %"), v == menu::see(s))).collect(),
            Vec::new(),
        ),
        Some(Item::Console) => {
            let chosen = menu::series_s(s);
            let running = crate::console::current() == crate::console::Console::SeriesS;
            let mut notes = vec![t("look.console.next").to_owned()];
            if menu::console_fixed() {
                notes.push(t("look.console.cli").to_owned());
            }
            notes.push(format!("\t{}", vcrr_core::i18n::format("menu.status.this_run", &[&console_name(running)])));
            (
                t("look.console.label").to_owned(),
                t("look.console.about").to_owned(),
                vec![(console_words[0].clone(), !chosen), (console_words[1].clone(), chosen)],
                notes,
            )
        }
        Some(&Item::Opt(o)) => {
            let opt = &s.opts[o];
            // The default named for whose it is: the game's or the layer's.
            let layer = opt.def.target.layer_default().is_some() || opt.def.ours_default().is_some();
            let short = vcrr_core::i18n::text(if layer { "menu.value.default" } else { "menu.value.title" });
            let shown = opt.display_text(None);
            let whose = t(if layer { "look.default.layer_name" } else { "look.default.title_name" });
            // "Default (Vcrr): DLSS ...", the value known after a colon.
            let detail = shown.strip_prefix(short).map(str::trim).and_then(|d| d.strip_prefix('(')).and_then(|d| d.strip_suffix(')'));
            let default_text = match detail {
                Some(d) if !d.is_empty() => format!("{whose}: {d}"),
                _ => whose.to_owned(),
            };
            let mut options = vec![(with_size(s, opt, None, default_text), opt.wanted.is_none())];
            options.extend((0..opt.def.choices.len()).map(|i| (with_size(s, opt, Some(i), opt.display_text(Some(i))), opt.wanted == Some(i))));
            let mut notes = Vec::new();
            if matches!(opt.def.key, "scaling_mode" | "upscaler_mode") {
                let (w, h) = output_size(s);
                notes.push(vcrr_core::i18n::format("look.res.output", &[&format!("{w} × {h}")]));
                if unused(s, opt) {
                    notes.push(t(if opt.def.key == "scaling_mode" { "look.res.unused_upscaler" } else { "look.res.needs_upscaler" }).to_owned());
                }
            }
            match (&opt.env, opt.def.env) {
                (Some((text, _)), Some(var)) => notes.push(vcrr_core::i18n::format("menu.effect.env", &[&var, text])),
                _ => {
                    let when = opt.when(s.live);
                    let soon = matches!(when, When::Now | When::Reset);
                    let running = if opt.wanted != opt.running && !soon {
                        vcrr_core::i18n::format("menu.status.this_run", &[&opt.display_text(opt.running)])
                    } else {
                        super::ours_status(opt.def.target)
                    };
                    // A line after a tab: plain help under the pink note, in white.
                    notes.push(format!("{}\t{running}", super::file::when_localized(when)));
                }
            }
            if opt.env.is_none() {
                // What the first value, the default, is.
                let key = if opt.def.target.layer_default().is_some() { "look.default.layer" } else { "look.default.title" };
                notes.push(format!("	{}", t(key)));
            }
            if s.manager.is_none() && opt.def.target.in_block() {
                notes.push(t("menu.status.no_hooks").to_owned());
            }
            (menu::setting_label(opt.def).to_owned(), menu::setting_about(opt.def).to_owned(), options, notes)
        }
        None => (String::new(), String::new(), Vec::new(), Vec::new()),
    };
    if tabs[tab].sections.iter().any(|s| s.title == "look.section.untested") {
        notes.push(format!("\t{}", t("menu.page_about.untested")));
    }
    let foot_note = match &s.menu.note {
        Some(note) => Some(note.clone()),
        None if pending_any => Some(t("look.pending_restart").to_owned()),
        None => None,
    };
    s.menu.look.scroll.resize(tabs.len(), 0.0);
    let layout = ListLayout::new(&lines, picked, s.menu.look.scroll[tab]);
    s.menu.look.scroll[tab] = layout.scroll;
    View {
        chinese,
        title: t("look.title").to_owned(),
        tabs: tabs.iter().map(|t_| upper(t(t_.name), chinese)).collect(),
        tab,
        lines,
        layout,
        picked,
        help_title: upper(&help_title, chinese),
        help_text,
        options,
        choosing: s.menu.look.choosing,
        notes,
        foot_note,
        pad: s.menu.look.pad,
        ps: s.menu.look.ps,
        ask_reset: s.menu.look.ask_reset,
        see: menu::see(s),
        text: text_size(s).2,
        words: Words {
            options: t("look.options").to_owned(),
            buttons: [
                (upper(t("look.foot.reset_all"), chinese), 'Y'),
                (upper(t("look.foot.reset_default"), chinese), 'X'),
                (upper(t("look.foot.switch_tab"), chinese), 'T'),
                (upper(t("look.foot.select"), chinese), 'A'),
                (upper(t("look.foot.back"), chinese), 'B'),
            ],
            reset_title: upper(t("look.reset.title"), chinese),
            reset_text: t("look.reset.text").to_owned(),
            yes: upper(t("look.reset.yes"), chinese),
            no: upper(t("look.reset.no"), chinese),
        },
    }
}

fn opt_of<'a>(s: &'a State, key: &str) -> Option<&'a super::Opt> {
    s.opts.iter().find(|o| o.def.key == key)
}

/// The value an option has in the file (the environment's first), if any.
fn value_of(opt: &super::Opt) -> Option<f64> {
    match &opt.env {
        Some((_, v)) => Some(*v),
        None => opt.wanted.map(|i| opt.def.choices[i].value),
    }
}

/// The output size chosen (at the next start), else the console's default.
fn output_size(s: &State) -> (u32, u32) {
    match opt_of(s, "resolution").and_then(value_of) {
        Some(v) => vcrr_game::settings::size_of(v),
        None if crate::console::current() == crate::console::Console::SeriesS => (1920, 1080),
        None => (3840, 2160),
    }
}

/// Whether DLSS or FSR upscales (the default is the layer's DLSS or FSR).
fn upscaler_on(s: &State) -> bool {
    opt_of(s, "upscaler").and_then(value_of).is_none_or(|v| v != 0.0)
}

/// Whether the option does nothing as the others stand.
fn unused(s: &State, opt: &super::Opt) -> bool {
    match opt.def.key {
        "scaling_mode" => upscaler_on(s),
        "upscaler_mode" => !upscaler_on(s),
        "dlss_preset" => opt_of(s, "upscaler").and_then(value_of).is_some_and(|v| v != 1.0),
        _ => false,
    }
}

/// The render size of a value of the render scale or of the upscaler's mode,
/// after its name: "2/3 · 1280 × 720".
fn with_size(s: &State, opt: &super::Opt, pick: Option<usize>, text: String) -> String {
    let (w, h) = output_size(s);
    let size = match opt.def.key {
        "scaling_mode" => {
            let i = match pick {
                Some(i) => Some(i),
                None => opt.title.map(|v| v as usize),
            };
            i.and_then(|i| opt.def.choices.get(i)).and_then(|c| {
                let (a, b) = c.text.split_once('/')?;
                let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
                Some(((w as f64 * a / b).round() as u32, (h as f64 * a / b).round() as u32))
            })
        }
        "upscaler_mode" => {
            let r = match &opt.env {
                Some((_, v)) => *v,
                None => pick.map_or(0.5, |i| opt.def.choices[i].value),
            };
            let side = |x: u32| (((x as f64 * r) / 16.0).round() as u32 * 16).max(16);
            Some((side(w), side(h)))
        }
        _ => None,
    };
    match size {
        Some((a, b)) => format!("{text} · {a} × {b}"),
        None => text,
    }
}

/// Shows the menu as it stands in the new look, from the next present on.
/// False if it cannot be (the caller shows the classic panel).
pub(super) fn show(s: &mut State) -> bool {
    use std::sync::OnceLock;
    use std::sync::atomic::Ordering::Relaxed;
    if s.opts.is_empty() || BROKEN.load(Relaxed) {
        return false;
    }
    let v = view(s);
    // A first painting, small and once, tells whether GDI paints at all.
    static PAINTS: OnceLock<bool> = OnceLock::new();
    if !*PAINTS.get_or_init(|| safe_paint(&v, 320, 180).is_some()) {
        return false;
    }
    // The picture is painted on a thread of its own at the output's last size, so the
    // presenting thread never waits for it: until it is done the picture before stays shown
    // (the painter gives nothing, and is asked again at the next present). At another size, or
    // the first time, it is painted where it is asked for.
    let size = PAINTED_SIZE.load(Relaxed);
    let ready: Arc<OnceLock<Option<Painted>>> = Arc::new(OnceLock::new());
    let threaded = size != 0 && {
        let (v, ready) = (v.clone(), Arc::clone(&ready));
        let (w, h) = ((size >> 32) as u32, size as u32);
        std::thread::Builder::new()
            .name("settings: paint".into())
            .spawn(move || {
                let _ = ready.set(safe_paint(&v, w, h));
            })
            .is_ok()
    };
    vcrr_gpu::overlay::show_painted(Arc::new(move |w, h| {
        let asked = u64::from(w) << 32 | u64::from(h);
        PAINTED_SIZE.store(asked, Relaxed);
        if threaded && asked == size {
            return match ready.get() {
                None => None,
                Some(Some(picture)) => Some(picture.clone()),
                Some(None) => safe_paint(&v, w, h),
            };
        }
        safe_paint(&v, w, h)
    }));
    true
}

/// [`paint`], with a panic in it caught: the menu then shows nothing new instead of stopping
/// the thread that asked (input, or presenting), and the next opening takes the classic panel.
fn safe_paint(v: &View, w: u32, h: u32) -> Option<Painted> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| paint(v, w, h))) {
        Ok(painted) => painted,
        Err(_) => {
            BROKEN.store(true, std::sync::atomic::Ordering::Relaxed);
            tracing::error!("settings: painting the menu panicked; the classic panel is shown from now on");
            None
        }
    }
}

/// Painting the menu panicked once: the classic panel is shown.
static BROKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A picture of the menu: its width, height and pixels.
type Painted = (u32, u32, Vec<[u8; 4]>);

/// The output size the menu was last painted for (width above height), 0 before.
static PAINTED_SIZE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

// ---------------------------------------------------------------- painting

type Rgb = (u8, u8, u8);

// The palette of a dark system window: graphite grounds, soft greys for what is secondary, and
// one blue for what is picked.
const WHITE: Rgb = (0xFF, 0xFF, 0xFF);
const LABEL: Rgb = (0xF5, 0xF5, 0xF7);
const GREY: Rgb = (0x98, 0x98, 0x9F);
const GREY_DIM: Rgb = (0x6C, 0x6C, 0x70);
const SHADE: Rgb = (0x0B, 0x0B, 0x0D);
const WINDOW: Rgb = (0x1C, 0x1C, 0x1E);
const SIDEBAR: Rgb = (0x2A, 0x2A, 0x2D);
const GROUP: Rgb = (0x2C, 0x2C, 0x2E);
const SEPARATOR: Rgb = (0x48, 0x48, 0x4A);
const KEY_CAP: Rgb = (0x3A, 0x3A, 0x3C);
const BLUE: Rgb = (0x0A, 0x84, 0xFF);
const GREEN: Rgb = (0x30, 0xD1, 0x58);
const ORANGE: Rgb = (0xFF, 0x9F, 0x0A);

const TITLE_FACE: &str = "Segoe UI Variable Display";
const HEAD_FACE: &str = "Segoe UI Variable Display";
const BODY_FACE: &str = "Segoe UI Variable Text";
const CHINESE_FACE: &str = "Microsoft YaHei UI";

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

#[repr(C)]
struct GdiSize {
    cx: i32,
    cy: i32,
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateDIBSection(
        hdc: *mut c_void,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, object: *mut c_void) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> *mut c_void;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn TextOutW(hdc: *mut c_void, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    fn GetTextExtentPoint32W(hdc: *mut c_void, text: *const u16, count: i32, size: *mut GdiSize) -> i32;
    fn GdiFlush() -> i32;
}

const TRANSPARENT: i32 = 1;
const ANTIALIASED_QUALITY: u32 = 4;
const DEFAULT_CHARSET: u32 = 1;

type Font = (&'static str, u32, i32);

/// A DIB section to paint on: shapes into its pixels, text with GDI as it
/// comes (GDI leaves the alpha byte of the pixels it touched at 0, which
/// [`Canvas::finish`] makes solid).
struct Canvas {
    dc: *mut c_void,
    bitmap: *mut c_void,
    old: *mut c_void,
    bits: *mut u8,
    w: i32,
    h: i32,
    fonts: HashMap<Font, *mut c_void>,
    chinese: bool,
}

impl Canvas {
    fn new(w: u32, h: u32, chinese: bool) -> Option<Canvas> {
        let info = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width: w as i32,
                height: -(h as i32),
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                x_pels_per_meter: 0,
                y_pels_per_meter: 0,
                clr_used: 0,
                clr_important: 0,
            },
            colors: [0],
        };
        // SAFETY: a DC and a DIB section of our own, released in `drop`.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            SetBkMode(dc, TRANSPARENT);
            Some(Canvas { dc, bitmap, old, bits: bits.cast(), w: w as i32, h: h as i32, fonts: HashMap::new(), chinese })
        }
    }

    fn px(&mut self) -> &mut [u8] {
        // SAFETY: the DIB section's pixels, 4 bytes each, ours while the canvas lives; GDI's
        // drawing so far is finished first.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize)
        }
    }

    fn font(&mut self, (face, px, weight): Font) -> *mut c_void {
        let face = if self.chinese { CHINESE_FACE } else { face };
        *self.fonts.entry((face, px, weight)).or_insert_with(|| {
            let name: Vec<u16> = face.encode_utf16().chain([0]).collect();
            // SAFETY: a font of our own, deleted in `drop`.
            unsafe { CreateFontW(-(px as i32), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, 0, 0, ANTIALIASED_QUALITY, 0, name.as_ptr()) }
        })
    }

    fn width(&mut self, text: &str, font: Font) -> f32 {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = GdiSize { cx: 0, cy: 0 };
        // SAFETY: our DC and font; the text and size are ours.
        unsafe {
            SelectObject(self.dc, f);
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut size);
        }
        size.cx as f32
    }

    /// Text at `x` with its middle at `mid`.
    fn text(&mut self, x: f32, mid: f32, text: &str, font: Font, (r, g, b): Rgb) {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        // The middle of a capital at `mid` (Segoe UI's: 0.73 of its size below the cell's top).
        let top = mid - font.1 as f32 * 0.73;
        // SAFETY: our DC and font; the text is ours.
        unsafe {
            SelectObject(self.dc, f);
            SetTextColor(self.dc, u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16);
            TextOutW(self.dc, x.round() as i32, top.round() as i32, wide.as_ptr(), wide.len() as i32);
        }
    }

    /// `text` cut with "…" to fit `room`.
    fn fitted(&mut self, text: &str, font: Font, room: f32) -> String {
        if self.width(text, font) <= room {
            return text.to_owned();
        }
        let chars: Vec<char> = text.chars().collect();
        for n in (0..chars.len()).rev() {
            let cut = chars[..n].iter().collect::<String>().trim_end().to_owned() + "…";
            if self.width(&cut, font) <= room {
                return cut;
            }
        }
        String::new()
    }

    /// `text` broken into lines no wider than `room`.
    fn wrap(&mut self, text: &str, font: Font, room: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        let cjk = text.chars().any(|c| vcrr_core::i18n::char_width(c) > 1);
        let pieces: Vec<String> =
            if cjk { text.chars().map(String::from).collect() } else { text.split_whitespace().map(|w| format!("{w} ")).collect() };
        for p in pieces {
            let next = format!("{line}{p}");
            if !line.is_empty() && self.width(next.trim_end(), font) > room {
                lines.push(line.trim_end().to_owned());
                line = p;
            } else {
                line = next;
            }
        }
        if !line.trim().is_empty() {
            lines.push(line.trim_end().to_owned());
        }
        lines
    }

    /// `rgb` over pixel `(x, y)` by `a`; `solid`: the pixel becomes as solid as that much of it.
    /// In whole numbers: the menu is painted on the presenting thread.
    fn put(px: &mut [u8], w: i32, h: i32, x: i32, y: i32, (r, g, b): Rgb, a: f32, solid: bool) {
        if x < 0 || y < 0 || x >= w || y >= h || a <= 0.0 {
            return;
        }
        let k = (a.min(1.0) * 255.0 + 0.5) as u32;
        if k == 0 {
            return;
        }
        let i = (y * w + x) as usize * 4;
        let p = &mut px[i..i + 4];
        let keep = 255 - k;
        let blend = |under: u8, over: u8| ((u32::from(under) * keep + u32::from(over) * k + 127) / 255) as u8;
        p[0] = blend(p[0], b);
        p[1] = blend(p[1], g);
        p[2] = blend(p[2], r);
        if solid {
            let old = if p[3] == 0 { 255 } else { u32::from(p[3]) };
            p[3] = (old + ((255 - old) * k + 127) / 255).clamp(1, 255) as u8;
        }
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: Rgb, a: f32, solid: bool) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            let cy = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
                let cx = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
                Self::put(px, w, h, x, y, rgb, a * cx * cy, solid);
            }
        }
    }

    /// A shape by its signed distance (negative inside) over its box, smoothed at the edge.
    fn shape(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), rgb: Rgb, a: f32, solid: bool, d: impl Fn(f32, f32) -> f32) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32 - 1).max(0)..(y1.ceil() as i32 + 1).min(h) {
            for x in (x0.floor() as i32 - 1).max(0)..(x1.ceil() as i32 + 1).min(w) {
                let cover = (0.5 - d(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                if cover > 0.0 {
                    Self::put(px, w, h, x, y, rgb, a * cover, solid);
                }
            }
        }
    }

    /// A rectangle with fully round ends, lying or standing (whichever side is longer).
    fn capsule(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: Rgb) {
        if !(w > 0.0 && h > 0.0) {
            return;
        }
        let r = w.min(h) / 2.0;
        // The segment the ends are round about, along the longer side.
        let (ax, bx) = (x + r, (x + w - r).max(x + r));
        let (ay, by) = (y + r, (y + h - r).max(y + r));
        self.shape((x, y, x + w, y + h), rgb, 1.0, true, |px, py| {
            let (qx, qy) = (px.clamp(ax, bx), py.clamp(ay, by));
            ((px - qx).powi(2) + (py - qy).powi(2)).sqrt() - r
        });
    }

    /// A rectangle with round corners of `r`, its distance to a point (negative inside).
    fn round_distance((x0, y0, x1, y1): (f32, f32, f32, f32), r: f32) -> impl Fn(f32, f32) -> f32 {
        let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
        let (cx, cy, hx, hy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0) / 2.0 - r, (y1 - y0) / 2.0 - r);
        move |px: f32, py: f32| {
            let dx = ((px - cx).abs() - hx).max(0.0);
            let dy = ((py - cy).abs() - hy).max(0.0);
            (dx * dx + dy * dy).sqrt() - r
        }
    }

    /// A rectangle with round corners, filled. Its distance is measured only near its edge.
    #[allow(clippy::too_many_arguments)]
    fn rounded(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, rgb: Rgb, a: f32, solid: bool) {
        let d = Self::round_distance((x0, y0, x1, y1), r);
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            let fy = y as f32 + 0.5;
            let straight = fy > y0 + r + 1.0 && fy < y1 - r - 1.0;
            let inside_y = fy > y0 + 1.0 && fy < y1 - 1.0;
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
                let fx = x as f32 + 0.5;
                let inside_x = fx > x0 + 1.0 && fx < x1 - 1.0;
                let middle = fx > x0 + r + 1.0 && fx < x1 - r - 1.0;
                let cover = if inside_x && inside_y && (straight || middle) { 1.0 } else { (0.5 - d(fx, fy)).clamp(0.0, 1.0) };
                if cover > 0.0 {
                    Self::put(px, w, h, x, y, rgb, a * cover, solid);
                }
            }
        }
    }

    /// The outline of such a rectangle, `t` wide, inside its edge; only the pixels near it are
    /// measured.
    #[allow(clippy::too_many_arguments)]
    fn rounded_edge(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, t: f32, rgb: Rgb, a: f32) {
        let d = Self::round_distance((x0, y0, x1, y1), r);
        let (w, h) = (self.w, self.h);
        let reach = r + t + 2.0;
        let band = (t + 2.0).ceil() as i32;
        let (l, rr) = (x0.floor() as i32 + band, x1.ceil() as i32 - band);
        let px = self.px();
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            let fy = y as f32 + 0.5;
            let near_y = fy < y0 + reach || fy > y1 - reach;
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
                if !near_y && x > l && x < rr {
                    continue;
                }
                let v = d(x as f32 + 0.5, fy);
                let cover = (0.5 - v.max(-v - t)).clamp(0.0, 1.0);
                if cover > 0.0 {
                    Self::put(px, w, h, x, y, rgb, a * cover, false);
                }
            }
        }
    }

    fn disc(&mut self, cx: f32, cy: f32, r: f32, rgb: Rgb) {
        self.shape((cx - r, cy - r, cx + r, cy + r), rgb, 1.0, true, |px, py| ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r);
    }

    fn ring(&mut self, cx: f32, cy: f32, r: f32, t: f32, rgb: Rgb) {
        self.shape((cx - r - t, cy - r - t, cx + r + t, cy + r + t), rgb, 1.0, true, |px, py| {
            (((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r).abs() - t / 2.0
        });
    }

    fn line(&mut self, (ax, ay): (f32, f32), (bx, by): (f32, f32), t: f32, rgb: Rgb) {
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        let r = t / 2.0;
        let b = (ax.min(bx) - r, ay.min(by) - r, ax.max(bx) + r, ay.max(by) + r);
        self.shape(b, rgb, 1.0, true, |px, py| {
            let s = (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0);
            ((px - ax - s * dx).powi(2) + (py - ay - s * dy).powi(2)).sqrt() - r
        });
    }

    /// A chevron pointing left or right, its middle at `(x, y)`, `h` high.
    fn chevron(&mut self, x: f32, y: f32, h: f32, right: bool, rgb: Rgb) {
        let w = h * 0.45 * if right { 1.0 } else { -1.0 };
        let t = (h * 0.13).max(1.4);
        self.line((x - w / 2.0, y - h / 2.0), (x + w / 2.0, y), t, rgb);
        self.line((x + w / 2.0, y), (x - w / 2.0, y + h / 2.0), t, rgb);
    }

    /// The picture as RGBA: GDI's letters (alpha left at 0) made solid.
    fn finish(mut self) -> Vec<[u8; 4]> {
        self.px().chunks_exact(4).map(|p| [p[2], p[1], p[0], if p[3] == 0 { 255 } else { p[3] }]).collect()
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: objects created by `new` and `font`, deselected before deletion.
        unsafe {
            SelectObject(self.dc, self.old);
            for &f in self.fonts.values() {
                DeleteObject(f);
            }
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn mix(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round().clamp(0.0, 255.0) as u8
}

fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    (mix(a.0, b.0, t), mix(a.1, b.1, t), mix(a.2, b.2, t))
}

/// The reference's measures scaled into the picture: `k` reference pixels to one, and the
/// 16:9 area's corner.
#[derive(Clone, Copy)]
struct Geo {
    k: f32,
    ox: f32,
    oy: f32,
    /// The text's own scale ([`TEXTS`]).
    text: f32,
}

impl Geo {
    fn x(&self, v: f32) -> f32 {
        self.ox + v * self.k
    }
    fn y(&self, v: f32) -> f32 {
        self.oy + v * self.k
    }
    fn s(&self, v: f32) -> f32 {
        v * self.k
    }
    fn px(&self, v: f32) -> u32 {
        (v * self.k * self.text).round().max(8.0) as u32
    }
}

/// A row's control, its right edge at `right` and its middle at `mid`: a switch, or the value
/// between two small chevrons.
#[allow(clippy::too_many_arguments)]
fn draw_control(
    c: &mut Canvas,
    geo: Geo,
    control: Control,
    value: &str,
    values: &[String],
    mid: f32,
    right: f32,
    picked: bool,
    dim: bool,
    font: Font,
    label_end: f32,
) {
    match control {
        Control::Switch(on) => {
            let (wd, ht) = (geo.s(51.0), geo.s(31.0));
            let x = right - wd;
            let track = if on {
                GREEN
            } else if picked {
                mix_rgb(BLUE, WHITE, 0.35)
            } else {
                (0x48, 0x48, 0x4C)
            };
            c.capsule(x, mid - ht / 2.0, wd, ht, track);
            let r = ht / 2.0 - geo.s(2.0);
            let cx = if on { x + wd - ht / 2.0 } else { x + ht / 2.0 };
            c.disc(cx, mid, r, WHITE);
        }
        Control::Choice => {
            let ink = if picked { WHITE } else if dim { GREY_DIM } else { GREY };
            let many = values.len() > 1;
            let ch = geo.s(13.0);
            let mut end = right;
            if many {
                c.chevron(end - geo.s(4.0), mid, ch, true, ink);
                end -= geo.s(24.0);
            }
            let room = (end - label_end - geo.s(60.0)).max(geo.s(160.0));
            let shown = c.fitted(value, font, room);
            let vw = c.width(&shown, font);
            c.text(end - vw, mid, &shown, font, ink);
            if many {
                c.chevron(end - vw - geo.s(18.0), mid, ch, false, ink);
            }
        }
    }
}

/// The glyph of a pad's face button `key` ('A', 'B', 'X', 'Y', as an Xbox pad names them) in a
/// disc of radius `r` around `(cx, mid)`: the Xbox letter in its colour, or the PlayStation
/// symbol in the same place.
#[allow(clippy::too_many_arguments)]
fn pad_glyph(c: &mut Canvas, geo: Geo, cx: f32, mid: f32, r: f32, key: char, ps: bool) {
    c.disc(cx, mid, r, KEY_CAP);
    let t = (r * 0.16).max(1.4);
    if ps {
        let s = r * 0.42;
        match key {
            'A' => {
                let blue = (0x7C, 0xB2, 0xF0);
                c.line((cx - s, mid - s), (cx + s, mid + s), t, blue);
                c.line((cx - s, mid + s), (cx + s, mid - s), t, blue);
            }
            'B' => c.ring(cx, mid, s, t, (0xFF, 0x6B, 0x6B)),
            'X' => {
                let pink = (0xE0, 0x8F, 0xD8);
                let q = s * 0.9;
                c.line((cx - q, mid - q), (cx + q, mid - q), t, pink);
                c.line((cx + q, mid - q), (cx + q, mid + q), t, pink);
                c.line((cx + q, mid + q), (cx - q, mid + q), t, pink);
                c.line((cx - q, mid + q), (cx - q, mid - q), t, pink);
            }
            _ => {
                let green = (0x4C, 0xD9, 0xA8);
                let (top, base) = (mid - s * 1.05, mid + s * 0.75);
                c.line((cx, top), (cx + s * 1.05, base), t, green);
                c.line((cx + s * 1.05, base), (cx - s * 1.05, base), t, green);
                c.line((cx - s * 1.05, base), (cx, top), t, green);
            }
        }
    } else {
        let colour = match key {
            'A' => (0x6C, 0xD0, 0x5E),
            'B' => (0xFF, 0x60, 0x5A),
            'X' => (0x4A, 0x9E, 0xFF),
            _ => (0xFF, 0xD0, 0x40),
        };
        let k = key.to_string();
        let kf = (HEAD_FACE, geo.px(19.0), 700);
        let kw = c.width(&k, kf);
        c.text(cx - kw / 2.0, mid, &k, kf, colour);
    }
}

/// A key cap: `word` on a rounded grey key, ending at `right`. Its width.
fn key_cap(c: &mut Canvas, geo: Geo, right: f32, mid: f32, word: &str) -> f32 {
    let font = (HEAD_FACE, geo.px(17.0), 600);
    let h = geo.s(30.0) * geo.text;
    let w = (c.width(word, font) + geo.s(18.0)).max(h);
    c.rounded(right - w, mid - h / 2.0, right, mid + h / 2.0, geo.s(7.0), KEY_CAP, 1.0, true);
    let tw = c.width(word, font);
    c.text(right - w + (w - tw) / 2.0, mid, word, font, LABEL);
    w
}

/// The keys that turn the tabs, as the device used last names them.
fn tab_keys(pad: bool, ps: bool) -> (&'static str, &'static str) {
    match (pad, ps) {
        (true, true) => ("L1", "R1"),
        (true, false) => ("LB", "RB"),
        _ => ("Q", "E"),
    }
}

/// A button's word and its key at the foot, ending at `right`. Where it begins.
#[allow(clippy::too_many_arguments)]
fn foot_button(c: &mut Canvas, geo: Geo, right: f32, mid: f32, word: &str, key: char, pad: bool, ps: bool, px: u32) -> f32 {
    let gap = geo.s(10.0) * geo.text;
    let key_w = if key == 'T' {
        let (l, r) = tab_keys(pad, ps);
        key_cap(c, geo, right, mid, &format!("{l} / {r}"))
    } else if pad {
        let r = geo.s(15.0) * geo.text;
        pad_glyph(c, geo, right - r, mid, r, key, ps);
        2.0 * r
    } else {
        key_cap(
            c,
            geo,
            right,
            mid,
            match key {
                'A' => "Enter",
                'X' => "Space",
                'Y' => "F",
                _ => "Esc",
            },
        )
    };
    let font = (BODY_FACE, px, 400);
    let ww = c.width(word, font);
    let x = right - key_w - gap - ww;
    c.text(x, mid, word, font, GREY);
    x
}

/// A check mark, its middle at `(x, y)`, `h` high.
fn check(c: &mut Canvas, x: f32, y: f32, h: f32, rgb: Rgb) {
    let t = (h * 0.16).max(1.5);
    c.line((x - h * 0.45, y), (x - h * 0.12, y + h * 0.33), t, rgb);
    c.line((x - h * 0.12, y + h * 0.33), (x + h * 0.48, y - h * 0.38), t, rgb);
}

/// The picture of `v` for an output `w` x `h`: a dark window in the middle of the game, the
/// tabs in a sidebar on its left, the tab's rows in grouped lists in the middle, what the row
/// does on the right, and the buttons at its foot.
fn paint(v: &View, w: u32, h: u32) -> Option<Painted> {
    if w < 64 || h < 36 {
        return None;
    }
    let mut c = Canvas::new(w, h, v.chinese)?;
    let k = (w as f32 / 1920.0).min(h as f32 / 1080.0);
    let geo = Geo { k, ox: (w as f32 - 1920.0 * k) / 2.0, oy: (h as f32 - 1080.0 * k) / 2.0, text: v.text };
    // The ground: the game dimmed, and the window over it, both see-through as asked (the
    // window as much as `see` says, what is around it half again). Laid at once, so every pixel
    // has its alpha (GDI's letters leave theirs at 0, made solid when finished).
    let solid = 1.0 - f32::from(v.see) / 100.0;
    let (wx0, wy0, wx1, wy1) = (geo.x(36.0), geo.y(30.0), geo.x(1884.0), geo.y(1050.0));
    let window = Canvas::round_distance((wx0, wy0, wx1, wy1), geo.s(26.0));
    {
        let around = (255.0 * solid * 0.5).round().max(1.0);
        let inside = (255.0 * solid).round().max(1.0);
        let pixel = |cover: f32| {
            let col = mix_rgb(SHADE, WINDOW, cover);
            [col.2, col.1, col.0, (around + (inside - around) * cover).round() as u8]
        };
        let (out, full) = (pixel(0.0), pixel(1.0));
        // Only the pixels near the window's edge are measured; the rest are one of two.
        let r = geo.s(26.0) + 2.0;
        let px = c.px();
        for y in 0..h as usize {
            let fy = y as f32 + 0.5;
            let row = &mut px[y * w as usize * 4..(y + 1) * w as usize * 4];
            if fy < wy0 - 1.0 || fy > wy1 + 1.0 {
                for p in row.chunks_exact_mut(4) {
                    p.copy_from_slice(&out);
                }
                continue;
            }
            let near_top_or_bottom = fy < wy0 + r || fy > wy1 - r;
            for (x, p) in row.chunks_exact_mut(4).enumerate() {
                let fx = x as f32 + 0.5;
                let v = if fx < wx0 - 1.0 || fx > wx1 + 1.0 {
                    out
                } else if !near_top_or_bottom && fx > wx0 + 1.0 && fx < wx1 - 1.0 {
                    full
                } else {
                    pixel((0.5 - window(fx, fy)).clamp(0.0, 1.0))
                };
                p.copy_from_slice(&v);
            }
        }
    }
    c.rounded_edge(wx0, wy0, wx1, wy1, geo.s(26.0), geo.s(1.0).max(1.0), WHITE, 0.10);

    let hair = geo.s(1.0).max(1.0);
    let label_font = (BODY_FACE, geo.px(24.0), 400);
    let value_font = (BODY_FACE, geo.px(23.0), 400);
    let caption_font = (HEAD_FACE, geo.px(19.0), 600);
    let help_font = (BODY_FACE, geo.px(23.0), 400);
    let help_strong = (BODY_FACE, geo.px(23.0), 600);

    // The sidebar: the menu's name, then a row a tab, the tab shown in blue.
    let (sx0, sx1): (f32, f32) = (52.0, 352.0);
    c.rounded(geo.x(sx0), geo.y(46.0), geo.x(sx1), geo.y(964.0), geo.s(18.0), SIDEBAR, 1.0, false);
    c.text(geo.x(sx0 + 24.0), geo.y(96.0), &v.title, (TITLE_FACE, geo.px(30.0), 600), LABEL);
    let tab_font = (BODY_FACE, geo.px(23.0), 400);
    let tab_strong = (BODY_FACE, geo.px(23.0), 600);
    let (tab_top, tab_bottom) = (140.0, 950.0);
    let tab_h = ((tab_bottom - tab_top) / v.tabs.len().max(1) as f32).min(52.0);
    for (i, name) in v.tabs.iter().enumerate() {
        let y0 = tab_top + i as f32 * tab_h;
        let mid = geo.y(y0 + tab_h / 2.0);
        let active = i == v.tab;
        if active {
            c.rounded(geo.x(sx0 + 10.0), geo.y(y0 + 3.0), geo.x(sx1 - 10.0), geo.y(y0 + tab_h - 3.0), geo.s(10.0), BLUE, 1.0, true);
        }
        let f = if active { tab_strong } else { tab_font };
        let name = c.fitted(name, f, geo.s(sx1 - sx0 - 52.0));
        c.text(geo.x(sx0 + 24.0), mid, &name, f, if active { WHITE } else { LABEL });
    }

    // The list: the tab's name over it, then its sections as rounded groups of rows 60 high,
    // each section's name above its group; the list scrolls to keep the row picked in sight.
    let (lx0, lx1): (f32, f32) = (388.0, 1160.0);
    if let Some(name) = v.tabs.get(v.tab) {
        c.text(geo.x(lx0 + 4.0), geo.y(96.0), name, (TITLE_FACE, geo.px(34.0), 600), LABEL);
    }
    let (top, bottom) = (LIST_TOP, LIST_BOTTOM);
    // Where each line lies and how far the list is scrolled, kept from one
    // view to the next (`ListLayout`): moving up does not jump the list.
    // (Laid out anew if the view's layout is not of its lines.)
    let made;
    let layout = if v.layout.bounds.len() == v.lines.len() {
        &v.layout
    } else {
        made = ListLayout::new(&v.lines, v.picked, v.layout.scroll);
        &made
    };
    let ys = &layout.bounds;
    let scroll = layout.scroll;
    let shown = |(y0, y1): (f32, f32)| (y0 - scroll, y1 - scroll);
    let in_sight = |(y0, y1): (f32, f32)| y0 >= top - 0.5 && y1 <= bottom + 0.5;
    // The groups' grounds first: each run of rows in sight, rounded at its ends.
    {
        let mut i = 0;
        while i < v.lines.len() {
            if !matches!(v.lines[i], Line::Row { .. }) {
                i += 1;
                continue;
            }
            let start = i;
            while i < v.lines.len() && matches!(v.lines[i], Line::Row { .. }) {
                i += 1;
            }
            let rows: Vec<(f32, f32)> = (start..i).map(|n| shown(ys[n])).filter(|&r| in_sight(r)).collect();
            if let (Some(a), Some(b)) = (rows.first(), rows.last()) {
                c.rounded(geo.x(lx0), geo.y(a.0), geo.x(lx1), geo.y(b.1), geo.s(14.0), GROUP, 1.0, false);
            }
        }
    }
    let mut counter = (0, 0);
    for (i, (l, &span)) in v.lines.iter().zip(ys).enumerate() {
        if matches!(l, Line::Row { .. }) {
            counter.1 += 1;
            if i == v.picked {
                counter.0 = counter.1;
            }
        }
        let (y0, y1) = shown(span);
        if !in_sight((y0, y1)) {
            continue;
        }
        // A heading is not left at the foot without its first row.
        if matches!(l, Line::Heading(_)) && ys.get(i + 1).is_some_and(|&(_, next)| next - scroll > bottom + 0.5) {
            continue;
        }
        let mid = geo.y((y0 + y1) / 2.0);
        match l {
            Line::Heading(title) => c.text(geo.x(lx0 + 18.0), geo.y(y1 - 16.0), title, caption_font, GREY),
            Line::Row { label, value, values, control, dim, pending } => {
                let picked = i == v.picked;
                // A hairline between rows of a group, from the label's start.
                let next_is_row = matches!(v.lines.get(i + 1), Some(Line::Row { .. }));
                if next_is_row && !picked && v.picked != i + 1 {
                    c.rect(geo.x(lx0 + 22.0), geo.y(y1) - hair, geo.x(lx1), geo.y(y1), SEPARATOR, 0.8, false);
                }
                if picked {
                    c.rounded(geo.x(lx0 + 4.0), geo.y(y0 + 4.0), geo.x(lx1 - 4.0), geo.y(y1 - 4.0), geo.s(11.0), BLUE, 1.0, true);
                }
                let ink = if picked { WHITE } else if *dim { GREY_DIM } else { LABEL };
                if *pending {
                    c.disc(geo.x(lx0 + 13.0), mid, geo.s(3.5), if picked { WHITE } else { ORANGE });
                }
                let label = c.fitted(label, label_font, geo.s(470.0));
                c.text(geo.x(lx0 + 24.0), mid, &label, label_font, ink);
                let label_end = geo.x(lx0 + 24.0) + c.width(&label, label_font);
                draw_control(&mut c, geo, *control, value, values, mid, geo.x(lx1 - 22.0), picked, *dim, value_font, label_end);
            }
        }
    }
    // Where the row picked is in the list, under it: "17 of 24", as "17 / 24".
    if counter.0 > 0 {
        let (cf, cy) = ((BODY_FACE, geo.px(20.0), 400), geo.y(950.0));
        let here = counter.0.to_string();
        let rest = format!(" / {}", counter.1);
        c.text(geo.x(lx0 + 18.0), cy, &here, cf, LABEL);
        let hw = c.width(&here, cf);
        c.text(geo.x(lx0 + 18.0) + hw, cy, &rest, cf, GREY);
    }
    // More above or below: a thin capsule at the list's right, as long as the part shown.
    let total = ys.last().map_or(top, |l| l.1) - top;
    if total > bottom - top + 0.5 {
        let shown_part = (bottom - top) / total;
        let t0 = top + (bottom - top) * (scroll / total);
        let t1 = (t0 + (bottom - top) * shown_part).min(bottom);
        c.capsule(geo.x(lx1 + 8.0), geo.y(t0), geo.s(5.0), geo.y(t1) - geo.y(t0), (0x5A, 0x5A, 0x5E));
    }

    // What the row does, on the right, in a group of its own: its name, the help, the values
    // it takes (the one it has checked, the one the cursor is on in blue), and any notes.
    let (hx0, hx1): (f32, f32) = (1196.0, 1848.0);
    let (ix0, ix1) = (hx0 + 28.0, hx1 - 28.0);
    c.rounded(geo.x(hx0), geo.y(top), geo.x(hx1), geo.y(bottom), geo.s(16.0), GROUP, 1.0, false);
    let mut hy = top + 46.0;
    for l in c.wrap(&v.help_title, (HEAD_FACE, geo.px(28.0), 600), geo.s(ix1 - ix0)) {
        c.text(geo.x(ix0), geo.y(hy), &l, (HEAD_FACE, geo.px(28.0), 600), LABEL);
        hy += 38.0;
    }
    hy += 12.0;
    let step = 35.0;
    for l in c.wrap(&v.help_text, help_font, geo.s(ix1 - ix0)) {
        if hy > bottom - 24.0 {
            break;
        }
        c.text(geo.x(ix0), geo.y(hy), &l, help_font, GREY);
        hy += step;
    }
    if v.options.len() > 1 {
        hy += 18.0;
        c.text(geo.x(ix0), geo.y(hy), &v.words.options, caption_font, GREY);
        hy += 40.0;
        for (n, (o, current)) in v.options.iter().enumerate() {
            if hy > bottom - 30.0 {
                break;
            }
            let on_it = v.choosing == Some(n);
            if on_it {
                c.rounded(geo.x(ix0 - 12.0), geo.y(hy - 20.0), geo.x(ix1 + 12.0), geo.y(hy + 20.0), geo.s(9.0), BLUE, 1.0, true);
            }
            if *current {
                check(&mut c, geo.x(ix0 + 8.0), geo.y(hy), geo.s(16.0), if on_it { WHITE } else { BLUE });
            }
            let ink = if on_it { WHITE } else { LABEL };
            let o = c.fitted(o, if *current { help_strong } else { help_font }, geo.s(ix1 - ix0 - 40.0));
            c.text(geo.x(ix0 + 32.0), geo.y(hy), &o, if *current { help_strong } else { help_font }, ink);
            hy += 42.0;
        }
    }
    if !v.notes.is_empty() {
        hy += 14.0;
        for note in &v.notes {
            // A line after a tab: plain help under the orange warning.
            let (warn, plain) = note.split_once('\t').unwrap_or((note.as_str(), ""));
            for (part, ink, f) in [(warn, ORANGE, help_font), (plain, GREY, help_font)] {
                for l in c.wrap(part, f, geo.s(ix1 - ix0)) {
                    if hy > bottom - 24.0 {
                        break;
                    }
                    c.text(geo.x(ix0), geo.y(hy), &l, f, ink);
                    hy += step;
                }
            }
        }
    }

    // The foot: a note on the left, the buttons on the right.
    let foot_mid = geo.y(1006.0);
    let foot_px = geo.px(21.0);
    let mut right = geo.x(1848.0);
    // (Under the alert its own two answers are the foot's.)
    for (word, key) in v.words.buttons.iter().rev().filter(|_| !v.ask_reset) {
        right = foot_button(&mut c, geo, right, foot_mid, word, *key, v.pad, v.ps, foot_px);
        right -= geo.s(30.0);
    }
    if let Some(note) = &v.foot_note {
        let f = (BODY_FACE, geo.px(21.0), 400);
        let room = (right - geo.x(76.0)).max(geo.s(200.0));
        let note = c.fitted(note, f, room);
        c.disc(geo.x(64.0), foot_mid, geo.s(4.0), ORANGE);
        c.text(geo.x(78.0), foot_mid, &note, f, LABEL);
    }

    // Reset the tab? An alert over it all: the rest dimmed, a small rounded card in the middle
    // with the question, what it does, and its two answers.
    if v.ask_reset {
        c.rect(0.0, 0.0, w as f32, h as f32, (0x00, 0x00, 0x00), 0.55, true);
        let (ax0, ax1) = (640.0, 1280.0);
        let title_font = (HEAD_FACE, geo.px(30.0), 600);
        let titles = c.wrap(&v.words.reset_title, title_font, geo.s(ax1 - ax0 - 80.0));
        let texts = c.wrap(&v.words.reset_text, help_font, geo.s(ax1 - ax0 - 80.0));
        let tall = 60.0 + titles.len() as f32 * 40.0 + 16.0 + texts.len() as f32 * 34.0 + 40.0 + 56.0 + 32.0;
        let ay0 = 540.0 - tall / 2.0;
        c.rounded(geo.x(ax0), geo.y(ay0), geo.x(ax1), geo.y(ay0 + tall), geo.s(22.0), (0x2C, 0x2C, 0x2E), 1.0, true);
        c.rounded_edge(geo.x(ax0), geo.y(ay0), geo.x(ax1), geo.y(ay0 + tall), geo.s(22.0), hair, WHITE, 0.12);
        let middle = geo.x((ax0 + ax1) / 2.0);
        let mut yy = ay0 + 60.0;
        for l in titles {
            let lw = c.width(&l, title_font);
            c.text(middle - lw / 2.0, geo.y(yy), &l, title_font, LABEL);
            yy += 40.0;
        }
        yy += 16.0;
        for l in texts {
            let lw = c.width(&l, help_font);
            c.text(middle - lw / 2.0, geo.y(yy), &l, help_font, GREY);
            yy += 34.0;
        }
        // The two answers side by side: no in grey, yes in blue.
        let by0 = ay0 + tall - 32.0 - 56.0;
        let pill_font = (BODY_FACE, geo.px(23.0), 600);
        for (x0, x1, word, fill) in [
            (ax0 + 32.0, (ax0 + ax1) / 2.0 - 8.0, &v.words.no, (0x48, 0x48, 0x4C)),
            ((ax0 + ax1) / 2.0 + 8.0, ax1 - 32.0, &v.words.yes, BLUE),
        ] {
            c.rounded(geo.x(x0), geo.y(by0), geo.x(x1), geo.y(by0 + 56.0), geo.s(12.0), fill, 1.0, true);
            let ww = c.width(word, pill_font);
            c.text(geo.x((x0 + x1) / 2.0) - ww / 2.0, geo.y(by0 + 28.0), word, pill_font, WHITE);
        }
        let mut right = geo.x(1848.0);
        right = foot_button(&mut c, geo, right, foot_mid, &v.words.no, 'B', v.pad, v.ps, foot_px);
        right -= geo.s(30.0);
        foot_button(&mut c, geo, right, foot_mid, &v.words.yes, 'A', v.pad, v.ps, foot_px);
    }
    Some((w, h, c.finish()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untested_tabs() {
        assert_eq!(untested_tab("shadow_soft_shadows"), 1);
        assert_eq!(untested_tab("rt_local_shadows"), 1);
        assert_eq!(untested_tab("water_quality"), 3);
        assert_eq!(untested_tab("texture_distance_hd_models"), 2);
        assert_eq!(untested_tab("object_detail_distance"), 2);
        assert_eq!(untested_tab("lighting_quality"), 0);
    }

    #[test]
    fn the_display_tab_has_the_hdr_and_screen_effect_rows_and_each_is_an_option() {
        let display = LAYOUT.iter().find(|(tab, _)| *tab == "look.tab.display").expect("display tab");
        let section = |title: &str| display.1.iter().find(|(t, _)| *t == title).map(|(_, keys)| *keys);
        assert_eq!(section("look.section.hdr"), Some(&["hdr_tonemap", "hdr_peak_nits", "hdr_game_nits", "hdr_vignette", "hdr_black_floor", "hdr_exposure", "hdr_highlights", "hdr_shadows", "hdr_contrast", "hdr_saturation", "hdr_highlight_saturation", "hdr_blowout", "hdr_hue_correction", "hdr_grade_strength", "hdr_white_clip", "hdr_gamma_correction", "hdr_hue_processor", "hdr_per_channel", "hdr_blowout_restoration", "hdr_saturation_correction", "hdr_grade_hue_correction", "hdr_renodx_upgrade", "hdr_dither"][..]));
        assert_eq!(section("look.section.effects"), Some(&["vignette", "film_grain", "lens_flares", "night_windows", "+depth_of_field"][..]));
        for key in ["look.start.depth_of_field.label", "look.start.depth_of_field.about"] {
            assert_ne!(vcrr_core::i18n::text(key), key, "{key} has no text");
        }
        for key in ["hdr_tonemap", "hdr_peak_nits", "hdr_game_nits", "vignette", "film_grain", "lens_flares", "motion_blur"] {
            assert!(vcrr_game::settings::SETTINGS.iter().any(|s| s.key == key), "{key} is no option");
            assert!(
                LAYOUT.iter().flat_map(|(_, sections)| sections.iter()).any(|(_, keys)| keys.contains(&key)),
                "{key} has no row"
            );
        }
    }

    #[test]
    fn the_display_tab_has_the_weather_fix_row_and_it_is_an_option() {
        let display = LAYOUT.iter().find(|(tab, _)| *tab == "look.tab.display").expect("display tab");
        let section = display.1.iter().find(|(title, _)| *title == "look.section.weather").map(|(_, keys)| *keys);
        assert_eq!(section, Some(&["weather_fix"][..]));
        assert!(vcrr_game::settings::SETTINGS.iter().any(|s| s.key == "weather_fix"), "weather_fix is no option");
        // Its strings are in the catalog (every locale has every English key: `vcrr_core::i18n`).
        for key in ["look.section.weather", "setting.weather_fix.label", "setting.weather_fix.about"] {
            assert_ne!(vcrr_core::i18n::text(key), key, "{key} has no text");
        }
    }

    #[test]
    fn controls_tab_includes_keyboard_driving_toggle() {
        let controls = LAYOUT
            .iter()
            .find(|(tab, _)| *tab == "look.tab.controls")
            .expect("controls tab");
        assert!(
            controls
                .1
                .iter()
                .any(|(_, items)| items.contains(&"*keyboard_driving"))
        );
    }

    fn row(label: &str, control: Control) -> Line {
        Line::Row {
            label: label.into(),
            value: "b".into(),
            values: vec!["a".into(), "b".into()],
            control,
            dim: false,
            pending: true,
        }
    }

    fn sample(ask_reset: bool) -> View {
        let lines = vec![Line::Heading("H".into()), row("one", Control::Choice), row("two", Control::Switch(true))];
        View {
            layout: ListLayout::new(&lines, 1, 0.0),
            chinese: false,
            title: "VCRR SETTINGS".into(),
            tabs: (0..7).map(|i| format!("TAB NUMBER {i}")).collect(),
            tab: 5,
            lines,
            picked: 1,
            help_title: "T".into(),
            help_text: "some help text that wraps".into(),
            options: vec![("a".into(), true), ("b".into(), false)],
            choosing: None,
            notes: vec!["note\tplain".into()],
            foot_note: Some("pending".into()),
            pad: false,
            ps: false,
            ask_reset,
            see: 20,
            text: 1.0,
            words: Words {
                options: "Options".into(),
                buttons: [('Y', "RESET ALL"), ('X', "RESET"), ('T', "TAB"), ('A', "SELECT"), ('B', "BACK")].map(|(k, w)| (w.to_owned(), k)),
                reset_title: "RESET?".into(),
                reset_text: "text".into(),
                yes: "YES".into(),
                no: "NO".into(),
            },
        }
    }

    /// A list longer than the window shows a standing scroll bar (a capsule taller than wide),
    /// which once panicked on the input thread and left the menu open and unseen.
    #[test]
    fn paints_a_list_that_scrolls() {
        let mut v = sample(false);
        let row = Line::Row {
            label: "row".into(),
            value: "b".into(),
            values: vec!["a".into(), "b".into()],
            control: Control::Choice,
            dim: false,
            pending: false,
        };
        v.lines = std::iter::once(Line::Heading("H".into())).chain(std::iter::repeat_n(row, 40)).collect();
        for picked in [1, 20, 40] {
            v.picked = picked;
            for (w, h) in [(320, 180), (1280, 720), (1920, 1080), (3840, 2160)] {
                assert!(paint(&v, w, h).is_some(), "{w}x{h} picked {picked}");
            }
        }
    }

    #[test]
    fn capsules_lie_or_stand() {
        let mut c = Canvas::new(64, 64, false).expect("canvas");
        c.capsule(4.0, 4.0, 40.0, 10.0, WHITE);
        c.capsule(50.0, 4.0, 5.0, 50.0, WHITE);
        c.capsule(10.0, 30.0, 0.0, 10.0, WHITE);
    }

    #[test]
    fn moving_up_from_the_bottom_moves_the_highlight_inside_the_list() {
        use crate::settings::{Opt, SETTINGS, file};
        let mut state = State {
            path: Default::default(),
            file: file::File::parse(""),
            opts: SETTINGS.iter().map(|def| Opt {
                def, wanted: None, running: None, queued: None, title: None, env: None,
            }).collect(),
            menu: Default::default(),
            manager: None,
            live: false,
            applied: false,
        };
        // Up on the first Display option wraps to the last one.
        act_on(&mut state, UP);
        let last = view(&mut state);
        assert_eq!(last.layout.bounds[last.picked].1 - last.layout.scroll, LIST_BOTTOM);
        act_on(&mut state, UP);
        let up = view(&mut state);
        assert!(up.picked < last.picked);
        assert_eq!(up.layout.scroll, last.layout.scroll);
        assert!(up.layout.bounds[up.picked].1 - up.layout.scroll < LIST_BOTTOM);

        act_on(&mut state, NEXT_PAGE);
        assert_eq!(view(&mut state).layout.scroll, 0.0);
        act_on(&mut state, PREV_PAGE);
        let back = view(&mut state);
        assert_eq!((back.picked, back.layout.scroll), (up.picked, up.layout.scroll));
    }

    #[test]
    fn scrolling_up_keeps_the_heading_with_its_first_row() {
        let mut lines = vec![row("option", Control::Choice); 24];
        lines[9] = Line::Heading("section".into());
        let bottom = ListLayout::new(&lines, 23, 0.0);
        let up = ListLayout::new(&lines, 10, bottom.scroll);
        assert_eq!(up.bounds[9].0 - up.scroll, LIST_TOP);
        let short = ListLayout::new(&lines[..3], 2, up.scroll);
        assert_eq!(short.scroll, 0.0);
    }

    #[test]
    fn paints() {
        for ask in [false, true] {
            let (w, h, px) = paint(&sample(ask), 1280, 720).expect("painted");
            assert_eq!(px.len(), (w * h) as usize);
            assert!(px.iter().any(|p| p[3] == 255));
        }
        // The background is see-through.
        let (_, _, px) = paint(&sample(false), 1280, 720).unwrap();
        assert!(px.iter().any(|p| p[3] == 204));
    }

    /// A picture of the look in `VCRR_MENU_SHOT` (a .ppm file), to compare with a reference picture.
    #[test]
    #[ignore = "writes a picture; run with VCRR_MENU_SHOT"]
    fn look_picture() {
        let Some(path) = std::env::var_os("VCRR_MENU_SHOT") else { return };
        let ask = std::env::var_os("VCRR_MENU_SHOT_RESET").is_some();
        let mut view = sample(ask);
        let row = |label: &str, value: &str, values: &[&str], control, pending| Line::Row {
            label: label.into(),
            value: value.into(),
            values: values.iter().map(|v| (*v).to_owned()).collect(),
            control,
            dim: false,
            pending,
        };
        view.title = "VCRR Settings".into();
        view.tabs = ["Display", "Upscaling", "Frame generation", "Quality", "Shadows", "Textures", "Water", "Controls", "Menu", "System"]
            .map(String::from)
            .to_vec();
        view.tab = 0;
        view.lines = vec![
            Line::Heading("Output".into()),
            row("Console", "Series S", &["Series S", "Series X"], Control::Choice, false),
            row("Display mode", "Borderless", &["Windowed", "Borderless", "Fullscreen"], Control::Choice, false),
            row("Resolution", "2560 x 1440", &["1920 x 1080", "2560 x 1440"], Control::Choice, true),
            row("Frame rate cap", "Unlocked", &["30", "60", "Unlocked"], Control::Choice, false),
            row("V-Sync", "", &[], Control::Switch(false), false),
            Line::Heading("Picture".into()),
            row("HDR", "", &[], Control::Switch(true), false),
            row("Brightness", "100%", &["80%", "100%", "120%"], Control::Choice, false),
            row("Sharpening", "0.3", &["0", "0.3", "0.6"], Control::Choice, false),
        ];
        view.picked = 3;
        view.help_title = "Resolution".into();
        view.help_text = "The size of the picture the game draws before it is shown. Higher is sharper and costs more of the graphics card.".into();
        view.options = vec![("1920 x 1080".into(), false), ("2560 x 1440".into(), true), ("3840 x 2160".into(), false)];
        view.choosing = Some(1);
        view.notes = vec!["Takes effect at the next start.\tThe game keeps running with the size it has now.".into()];
        view.foot_note = Some("1 change takes effect at the next start".into());
        view.words.buttons =
            [('Y', "Reset all"), ('X', "Reset"), ('T', "Tab"), ('A', "Select"), ('B', "Back")].map(|(k, w)| (w.to_owned(), k));
        view.words.reset_title = "Reset this tab?".into();
        view.words.reset_text = "Every option of Display goes back to its default.".into();
        view.words.yes = "Reset".into();
        view.words.no = "Cancel".into();
        view.pad = std::env::var_os("VCRR_MENU_SHOT_PAD").is_some();
        view.ps = std::env::var_os("VCRR_MENU_SHOT_PS").is_some();
        let started = std::time::Instant::now();
        let (w, h, px) = paint(&view, 1920, 1080).unwrap();
        eprintln!("painted 1920 x 1080 in {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
        let started = std::time::Instant::now();
        let _ = paint(&view, 2560, 1440).unwrap();
        eprintln!("painted 2560 x 1440 in {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        for (n, p) in px.iter().enumerate() {
            // Over a sunset, as the game might be behind it.
            let (x, y) = ((n as u32 % w) as f32 / w as f32, (n as u32 / w) as f32 / h as f32);
            let back = [200.0 + 50.0 * x, 120.0 - 40.0 * x + 30.0 * y, 90.0 + 100.0 * x - 40.0 * y];
            let a = f32::from(p[3]) / 255.0;
            for ch in 0..3 {
                ppm.push((f32::from(p[ch]) * a + back[ch] * (1.0 - a)).round().clamp(0.0, 255.0) as u8);
            }
        }
        std::fs::write(path, ppm).unwrap();
    }
}
