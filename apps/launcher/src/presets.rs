//! The graphics levels a player picks from, lightest first: which console the game sees
//! (`--console`, as `series-s.cmd` and `series-x.cmd` pick it) and the title's own settings
//! (`settings.ini`'s `[untested]`, [`LOW_GRAPHICS`] and [`PS5_PRO_GRAPHICS`]). The output size, the upscaler's mode, Ray
//! Reconstruction and frame generation are picked apart from it, and [`recommended`] fills in all four for a PC.

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Preset {
    pub id: &'static str,
    /// "series-s" or "series-x".
    pub console: &'static str,
}

/// In the order they are shown (GTX 1650+, Low, Medium, High, Ultra): the lightest first.
pub const PRESETS: [Preset; 5] = [
    Preset { id: "gtx", console: "series-s" },
    Preset { id: "low", console: "series-s" },
    Preset { id: "series-s", console: "series-s" },
    Preset { id: "series-x", console: "series-x" },
    Preset { id: "ps5-pro", console: "series-x" },
];

/// The upscaler modes to pick from, the fastest first (`settings.ini`'s `upscaler_mode`; the
/// launcher's Settings and the F10 menu have the rest).
pub const MODES: [&str; 3] = ["performance", "balanced", "quality"];

/// The mode of [`MODES`] named `name`.
pub fn mode(name: &str) -> Option<&'static str> {
    MODES.into_iter().find(|m| *m == name)
}

/// Everything the first setup asks for.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pick {
    pub preset: &'static str,
    /// `options.ini`'s `resolution`.
    pub resolution: &'static str,
    /// One of [`MODES`].
    pub mode: &'static str,
    /// Frame generation 2x (on cards that have it: RTX 40 and later).
    pub framegen: bool,
}

/// The title's own settings (`settings.ini`'s `[untested]`) of the Low preset, under the Series S
/// profile, for cards with 4 GB of video memory: the title's own `low` of each. All of them are
/// lines of [`PS5_PRO_GRAPHICS`] too, so every other preset takes them back.
///
/// `shadow_soft_shadows` is at `medium`: at `low` the water loses its green around the camera, at no
/// gain (33.6 to 34.3 ms a frame at `low`, 33.9 at `medium`, 33.6 at `high`: PS5 Pro, 1440p, an
/// RTX 4060 Laptop).
///
/// Not among them: `lighting_quality`, `global_illumination_quality` and `reflection_quality`. At
/// `low` the light on door frames, railings and metal sparkles from frame to frame (1.1% of the
/// picture's 8 px blocks flash, against 0.02% with these three left to the title).
pub const LOW_GRAPHICS: &[(&str, &str)] = &[
    ("particle_quality", "low"), ("subsurface_scatter_quality", "low"), ("tessellation", "low"),
    ("volumetrics_quality", "low"), ("water_quality", "low"), ("decal_quality", "low"),
    ("deepsurface_quality", "low"), ("fur_display_quality", "low"), ("hair_simulation_quality", "low"),
    ("texture_streaming_quality", "low"), ("ped_max_texture_quality", "low"), ("vehicle_max_texture_quality", "low"),
    ("weapon_max_texture_quality", "low"), ("pom_quality", "low"), ("shadow_alpha_shadow_quality", "low"),
    ("shadow_grass_shadows", "low"), ("water_lighting_quality", "low"), ("water_simulation_quality", "low"),
    ("water_surface_wave_sim_quality", "low"), ("timecycle_quality", "low"), ("bvh_quality", "low"),
    ("mirror_quality", "low"), ("directional_shadow_quality", "low"), ("local_shadow_quality", "low"),
    ("shadow_soft_shadows", "medium"),
];

/// Tuned for GTX 1650 and up (non-RTX / 4 GB+): keeps clean lighting, medium textures/cars/water/decals
/// and green-water soft shadows while turning off RT shadow passes, heavy volumetrics, MSAA, and
/// enabling Variable Rate Shading (VRS) for high playable FPS without potato visuals.
pub const GTX_GRAPHICS: &[(&str, &str)] = &[
    ("texture_quality", "medium"), ("water_quality", "medium"), ("decal_quality", "medium"),
    ("vehicle_max_texture_quality", "medium"), ("shadow_soft_shadows", "medium"),
    ("particle_quality", "low"), ("subsurface_scatter_quality", "low"), ("tessellation", "low"),
    ("volumetrics_quality", "low"), ("deepsurface_quality", "low"), ("fur_display_quality", "low"),
    ("hair_simulation_quality", "low"), ("texture_streaming_quality", "low"), ("ped_max_texture_quality", "low"),
    ("weapon_max_texture_quality", "low"), ("pom_quality", "low"), ("shadow_alpha_shadow_quality", "low"),
    ("shadow_grass_shadows", "low"), ("water_lighting_quality", "low"), ("water_simulation_quality", "low"),
    ("water_surface_wave_sim_quality", "low"), ("timecycle_quality", "low"), ("bvh_quality", "low"),
    ("mirror_quality", "low"), ("directional_shadow_quality", "low"), ("local_shadow_quality", "low"),
    ("rt_lod_light_shadows", "off"), ("rt_dynamic_shadows", "off"),
    ("shadow_alpha_tinted_shadows", "off"), ("shadow_long_shadows", "off"), ("shadow_particle_shadows", "off"),
    ("vehicle_hd_count", "0"), ("directional_screen_space_shadow_quality", "0"),
    ("map_msaa", "off"), ("vrs_enabled", "on"),
];

/// The title's own settings (`settings.ini`'s `[untested]`) of the PS5 Pro preset: high and
/// ultra where the Series X profile has medium, ray-traced shadows on.
pub const PS5_PRO_GRAPHICS: &[(&str, &str)] = &[
    ("lighting_quality", "high"), ("particle_quality", "high"), ("subsurface_scatter_quality", "high"),
    ("tessellation", "high"), ("texture_quality", "high"), ("volumetrics_quality", "high"),
    ("water_quality", "high"), ("decal_quality", "high"), ("deepsurface_quality", "high"),
    ("fur_display_quality", "high"), ("hair_simulation_quality", "high"), ("texture_streaming_quality", "high"),
    ("ped_max_texture_quality", "high"), ("pom_quality", "high"), ("shadow_alpha_shadow_quality", "high"),
    ("shadow_grass_shadows", "high"), ("shadow_alpha_tinted_shadows", "on"), ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"), ("tree_tessellation_enabled", "off"), ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "2"), ("volumetrics_raymarch_resolution_unclamped", "on"), ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"), ("water_surface_wave_sim_quality", "high"), ("weapon_max_texture_quality", "medium"),
    ("map_msaa", "on"), ("vrs_enabled", "off"), ("timecycle_quality", "medium"), ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "low"), ("rt_lod_light_shadows", "on"), ("rt_dynamic_shadows", "on"),
    ("global_illumination_quality", "high"), ("reflection_quality", "high"), ("mirror_quality", "high"),
    ("directional_shadow_quality", "medium"), ("local_shadow_quality", "low"), ("shadow_soft_shadows", "high"),
    ("directional_screen_space_shadow_quality", "2"),
];

/// What PS5 Pro trims below 12 GB of video memory: the lines that hold memory (the
/// ray-tracing structures, the texture limits of vehicles and people, how many vehicles are kept
/// in high detail). The lighting, shadows, water and the rest stay as they are.
pub const PS5_PRO_TRIMMED: &[(&str, &str)] = &[
    ("bvh_quality", "high"),
    ("vehicle_max_texture_quality", "high"),
    ("ped_max_texture_quality", "medium"),
    ("vehicle_hd_count", "1"),
    ("texture_streaming_quality", "medium"),
    ("volumetrics_quality", "medium"),
];

/// Whether PS5 Pro runs trimmed on a card of `vram_gb` (0 when not known: not trimmed). Drivers
/// report a little under a card's size.
pub fn trimmed(p: &Preset, vram_gb: f64) -> bool {
    p.id == "ps5-pro" && vram_gb > 0.0 && vram_gb + 0.6 < 12.0
}

/// The `[untested]` lines a preset writes: the PS5 Pro values (trimmed below 12 GB of video
/// memory, [`PS5_PRO_TRIMMED`]), those of [`LOW_GRAPHICS`], or `default` (the title's own, by the
/// console picked) for each of them, so leaving PS5 Pro or Low takes them all back.
pub fn graphics_lines(p: &Preset, vram_gb: f64) -> Vec<(&'static str, &'static str)> {
    let trim = trimmed(p, vram_gb);
    PS5_PRO_GRAPHICS
        .iter()
        .map(|&(k, v)| {
            if p.id == "gtx" {
                let gtx = GTX_GRAPHICS.iter().find(|(gk, _)| *gk == k);
                return (k, gtx.map_or("default", |(_, gv)| *gv));
            }
            if p.id != "ps5-pro" {
                let low = LOW_GRAPHICS.iter().find(|(lk, _)| p.id == "low" && *lk == k);
                return (k, low.map_or("default", |(_, lv)| *lv));
            }
            let v = PS5_PRO_TRIMMED.iter().find(|(tk, _)| trim && *tk == k).map_or(v, |(_, tv)| *tv);
            (k, v)
        })
        .collect()
}

/// The title's heavy `[untested]` lines no preset sets, which a picked preset still takes
/// back to `default`: left from a manual or older setup they kept costing frames after a
/// preset was chosen (a 6 GB card in the city: volumetric lighting at ultra and the
/// unclamped raymarch).
pub const PRESET_RESETS: &[(&str, &str)] = &[
    ("alpha_transmission", "default"),
    ("volumetrics_lighting_quality", "default"),
    ("decoration_resolution_shift", "default"),
    ("tex_lod_scale_global", "default"),
    ("lod_scale", "default"),
    ("grass_lod", "default"),
    ("graphics_quality_preset", "default"),
];

/// [`graphics_lines`] and [`PRESET_RESETS`]: every `[untested]` line a picked preset writes.
pub fn untested_lines(p: &Preset, vram_gb: f64) -> Vec<(&'static str, &'static str)> {
    let mut lines = graphics_lines(p, vram_gb);
    lines.extend(PRESET_RESETS.iter().filter(|(k, _)| !lines.iter().any(|(l, _)| l == k)).copied().collect::<Vec<_>>());
    lines
}

/// The preset named `id`. Before 0.5.0 a preset held the output size too: those two names are
/// the level they had.
pub fn by_id(id: &str) -> Option<&'static Preset> {
    let id = match id {
        "laptop" => "series-s",
        "series-x-4k" => "series-x",
        id => id,
    };
    PRESETS.iter().find(|p| p.id == id)
}

/// The upscaler a preset picked before 0.5.0 is moved to. Those presets wrote plain DLSS, and an
/// update leaves the title's `settings.ini` alone, so Ray Reconstruction stayed off until the
/// preset was picked again. `now` is what the title starts with; anything but that DLSS (FSR,
/// XeSS, off, Ray Reconstruction already) was chosen and stays.
pub fn moved_upscaler(p: &Preset, nvidia: bool, vram_gb: f64, now: Option<&str>) -> Option<&'static str> {
    let (_, new) = title_lines(p, nvidia, vram_gb, false, None, None, None)[0];
    (new == "dlss-rr" && now.is_some_and(|n| n.eq_ignore_ascii_case("dlss"))).then_some(new)
}

/// The soft shadows a preset picked before 0.6.0 is moved to: PS5 Pro and Low wrote `low`, at which
/// the water is dark around the camera, and an update leaves the title's `settings.ini` alone.
/// Anything but that `low` was chosen and stays.
pub fn moved_soft_shadows(p: &Preset, vram_gb: f64, now: Option<&str>) -> Option<&'static str> {
    let (_, new) = *graphics_lines(p, vram_gb).iter().find(|(k, _)| *k == "shadow_soft_shadows")?;
    (new != "default" && now.is_some_and(|n| n.eq_ignore_ascii_case("low"))).then_some(new)
}

/// The width and height of a size of [`crate::options::RESOLUTIONS`].
fn parts(size: &str) -> (u32, u32) {
    let (w, h) = size.split_once('x').unwrap_or_default();
    (w.parse().unwrap_or(1), h.parse().unwrap_or(1))
}

fn pixels((w, h): (u32, u32)) -> u32 {
    w.saturating_mul(h)
}

/// The size of [`crate::options::RESOLUTIONS`] a display of these pixels has.
fn own_size(display: Option<(u32, u32)>) -> Option<&'static str> {
    crate::options::RESOLUTIONS.into_iter().find(|r| Some(parts(r)) == display)
}

/// The size to start from on a display, of at least 1080p and at most `most` (what the card
/// runs): the display's own, else the one nearest to its shape (another shape leaves black bars),
/// and of those with that shape the one nearest to it in pixels.
fn nearest(display: (u32, u32), most: (u32, u32)) -> Option<&'static str> {
    let apart = |a: f64, b: f64| (a / b).ln().abs();
    let shape = |(w, h): (u32, u32)| f64::from(w.max(1)) / f64::from(h.max(1));
    let runs = || crate::options::RESOLUTIONS.into_iter().filter(|r| (pixels((1920, 1080))..=pixels(most)).contains(&pixels(parts(r))));
    let off = |r: &str| apart(shape(parts(r)), shape(display));
    let least = runs().map(off).min_by(f64::total_cmp)?;
    let far = |r: &str| apart(f64::from(pixels(parts(r))), f64::from(pixels(display).max(1)));
    // 2560x1080 and 3440x1440 are one shape (21:9), a hair apart.
    runs().filter(|r| off(r) < least + 0.03).min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// What fits this PC: PS5 Pro at the display's own size, or the nearest one ([`nearest`]), on every
/// card with the memory for it, so from 8 GB (below 12 GB less than 4K and DLSS Performance,
/// smaller targets). Smaller cards, and one whose memory is not known, get Series S rendered at
/// about 720p: on a 2560x1440 display as 1440p with DLSS Performance, else as 1080p (1200p on a
/// 16:10 display) with Quality, which Windows stretches over a 1440p display, blurred. Under 6 GB:
/// Low, at 1080p or 1200p with Performance. Measured on an 8 GB laptop card, Series X: 21.1 fps against 21.9 (medians of
/// minutes 2 to 7), and a visibly sharper picture. An 8 GB card reports about 7.8.
pub fn recommended(display: Option<(u32, u32)>, vram_gb: f64, card_has_framegen: bool) -> Pick {
    let fit = |most, unknown| display.and_then(|d| nearest(d, most)).unwrap_or(unknown);
    if vram_gb < 7.4 {
        let small = fit((1920, 1200), "1920x1080");
        let (preset, resolution, mode) = match own_size(display) {
            _ if vram_gb > 0.0 && vram_gb < 5.4 => ("low", small, "performance"),
            Some("2560x1440") => ("series-s", "2560x1440", "performance"),
            _ => ("series-s", small, "quality"),
        };
        return Pick { preset, resolution, mode, framegen: false };
    }
    let small = by_id("ps5-pro").is_some_and(|p| trimmed(p, vram_gb));
    let resolution = fit(if small { (3440, 1440) } else { (3840, 2160) }, "2560x1440");
    Pick { preset: "ps5-pro", resolution, mode: if small { "performance" } else { "balanced" }, framegen: card_has_framegen }
}

/// Hardware-aware recommendation: non-RTX NVIDIA cards (GTX 1650 / 1660 / 10-series) get the
/// `gtx` preset automatically with FSR 3.1 Performance + FSR 3.1 2x Frame Generation.
/// 4 GB GTX cards start at 720p so they stay inside DXGI's ~3.2 GB VRAM budget without WDDM paging;
/// 6-8 GB GTX cards start at 1080p/1200p.
pub fn recommended_for_gpu(display: Option<(u32, u32)>, hw: &crate::hw::Hardware) -> Pick {
    if hw.is_gtx() {
        let resolution = if hw.vram_gb > 0.0 && hw.vram_gb < 5.4 {
            "1280x720"
        } else {
            display.and_then(|d| nearest(d, (1920, 1200))).unwrap_or("1920x1080")
        };
        return Pick { preset: "gtx", resolution, mode: "performance", framegen: true };
    }
    recommended(display, hw.vram_gb, hw.framegen)
}

/// The output sizes the first setup offers: 1080p, 1440p, 4K, the display's own and the one
/// `recommended` names, smallest first.
pub fn sizes(display: Option<(u32, u32)>, recommended: &'static str) -> Vec<&'static str> {
    let mut out = vec!["1920x1080", "2560x1440", "3840x2160", recommended];
    out.extend(own_size(display));
    out.sort_by_key(|r| pixels(parts(r)));
    out.dedup();
    out
}

/// Whether a preset comes with DLSS Ray Reconstruction. PS5 Pro's own picture has ray-traced reflections
/// denoised by its upscaler, and this is that on NVIDIA. Medium and High get it from 8 GB, where it takes
/// the raw reflection rays: the title's own filter lets light on metal and glass flicker as the view
/// moves. It costs about 5 ms a frame on an RTX 4060 Laptop (PS5 Pro, 1440p, DLSS Performance: 32.7 fps
/// against 40.9 with plain DLSS), so the launcher asks.
pub fn reconstructs(p: &Preset, nvidia: bool, vram_gb: f64) -> bool {
    nvidia && (p.id == "ps5-pro" || matches!(p.id, "series-s" | "series-x") && vram_gb >= 7.4)
}

/// `settings.ini`'s `upscaler` on an NVIDIA card with Ray Reconstruction or without.
pub fn dlss(rr: bool) -> &'static str {
    if rr { "dlss-rr" } else { "dlss" }
}

/// The `settings.ini` lines (the `[picture]` section) of a preset, and of a mode and frame
/// generation where they were picked. The upscaler is DLSS on NVIDIA cards, FSR on others.
/// `rr` is Ray Reconstruction where the player picked it on or off, else the preset's ([`reconstructs`]).
pub fn title_lines(p: &Preset, nvidia: bool, vram_gb: f64, card_has_framegen: bool, mode: Option<&'static str>, framegen: Option<bool>, rr: Option<bool>) -> Vec<(&'static str, &'static str)> {
    let upscaler = if !nvidia || (p.id == "gtx" && rr.is_none()) {
        "fsr"
    } else {
        dlss(rr.unwrap_or_else(|| reconstructs(p, nvidia, vram_gb)))
    };
    let mut lines = vec![("upscaler", upscaler)];
    lines.extend(mode.map(|m| ("upscaler_mode", m)));
    if let Some(on) = framegen {
        lines.push(("frame_generation", if on { "2x" } else { "off" }));
        if on {
            lines.push(("frame_generator", if nvidia && card_has_framegen { "dlss" } else { "fsr" }));
        }
    }
    lines
}

/// Crash Guard's safer settings: Series S (smaller pools) and streamed textures a level coarser
/// (`texture_detail`, an option of the F10 menu).
pub const SAFER_TEXTURES: &str = "1 level down";

/// The `texture_detail` line: a level coarser with Crash Guard's safer settings, Low, and 4 GB
/// GTX cards; 6 GB+ GTX and higher presets keep the title's own texture detail.
pub fn texture_detail_for(preset: &str, safer: bool, vram_gb: f64) -> &'static str {
    if safer || by_id(preset).is_some_and(|p| p.id == "low" || (p.id == "gtx" && (vram_gb <= 0.0 || vram_gb < 5.4))) {
        SAFER_TEXTURES
    } else {
        "default"
    }
}

/// The `texture_detail` line without VRAM context (treats `gtx` conservatively as 4 GB).
pub fn texture_detail(preset: &str, safer: bool) -> &'static str {
    texture_detail_for(preset, safer, 0.0)
}

/// The `vram_limit` line for a preset: caps 4 GB GTX cards to `80%` so they stay below Windows'
/// ~3.2 GB WDDM spill cliff; 6 GB+ cards and all RTX presets keep `off`.
pub fn vram_limit(preset: &str, vram_gb: f64) -> &'static str {
    if by_id(preset).is_some_and(|p| p.id == "gtx") && vram_gb > 0.0 && vram_gb < 5.4 {
        "80%"
    } else {
        "off"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FHD: Option<(u32, u32)> = Some((1920, 1080));
    const QHD: Option<(u32, u32)> = Some((2560, 1440));
    const UHD: Option<(u32, u32)> = Some((3840, 2160));

    fn pick(preset: &'static str, resolution: &'static str, mode: &'static str, framegen: bool) -> Pick {
        Pick { preset, resolution, mode, framegen }
    }

    #[test]
    fn ps5_pro_is_filled_in_wherever_it_fits() {
        // 8 GB (as Windows reports a laptop 4060: 7.8): at most 1440p, DLSS Performance.
        assert_eq!(recommended(UHD, 7.8, true), pick("ps5-pro", "2560x1440", "performance", true));
        assert_eq!(recommended(Some((2560, 1600)), 7.8, true), pick("ps5-pro", "2560x1600", "performance", true));
        assert_eq!(recommended(FHD, 7.8, false), pick("ps5-pro", "1920x1080", "performance", false));
        // 12 GB and up: the display's own size, DLSS Balanced.
        for vram in [11.9, 15.7, 31.5] {
            assert_eq!(recommended(UHD, vram, true), pick("ps5-pro", "3840x2160", "balanced", true), "{vram}");
        }
        assert_eq!(recommended(None, 16.0, true).resolution, "2560x1440");
    }

    #[test]
    fn a_display_of_any_size_gets_the_nearest_one_the_card_runs() {
        // Display, then what is filled in with 4 GB, 6 GB, 8 GB and 16 GB of video memory.
        for (display, sizes) in [
            // 16:9
            ((1366, 768), ["1920x1080", "1920x1080", "1920x1080", "1920x1080"]),
            ((1600, 900), ["1920x1080", "1920x1080", "1920x1080", "1920x1080"]),
            ((1920, 1080), ["1920x1080", "1920x1080", "1920x1080", "1920x1080"]),
            ((2560, 1440), ["1920x1080", "2560x1440", "2560x1440", "2560x1440"]),
            ((3840, 2160), ["1920x1080", "1920x1080", "2560x1440", "3840x2160"]),
            ((5120, 2880), ["1920x1080", "1920x1080", "2560x1440", "3840x2160"]),
            // 16:10 and 3:2
            ((1680, 1050), ["1920x1200", "1920x1200", "1920x1200", "1920x1200"]),
            ((1920, 1200), ["1920x1200", "1920x1200", "1920x1200", "1920x1200"]),
            ((2560, 1600), ["1920x1200", "1920x1200", "2560x1600", "2560x1600"]),
            ((2880, 1800), ["1920x1200", "1920x1200", "2560x1600", "2560x1600"]),
            ((3840, 2400), ["1920x1200", "1920x1200", "2560x1600", "2560x1600"]),
            ((2256, 1504), ["1920x1200", "1920x1200", "2560x1600", "2560x1600"]),
            // 21:9 and 32:9
            ((2560, 1080), ["1920x1080", "1920x1080", "3440x1440", "3440x1440"]),
            ((3440, 1440), ["1920x1080", "1920x1080", "3440x1440", "3440x1440"]),
            ((3840, 1600), ["1920x1080", "1920x1080", "3440x1440", "3440x1440"]),
            ((3840, 1080), ["1920x1080", "1920x1080", "3840x1200", "5120x1440"]),
            ((3840, 1200), ["1920x1080", "1920x1080", "3840x1200", "3840x1200"]),
            ((5120, 1440), ["1920x1080", "1920x1080", "3840x1200", "5120x1440"]),
        ] {
            let filled_in = [3.9, 5.8, 7.8, 15.7].map(|vram| recommended(Some(display), vram, true).resolution);
            assert_eq!(filled_in, sizes, "{display:?}");
        }
        // A display turned on its side, or one that says nothing useful, still gets a size.
        for display in [(1080, 1920), (0, 0), (1, 1), (u32::MAX, u32::MAX)] {
            assert!(crate::options::RESOLUTIONS.contains(&recommended(Some(display), 15.7, true).resolution), "{display:?}");
        }
    }

    #[test]
    fn a_smaller_card_gets_the_lightest_at_the_same_render_size_on_every_display() {
        for vram in [0.0, 5.8] {
            assert_eq!(recommended(QHD, vram, true), pick("series-s", "2560x1440", "performance", false), "{vram}");
            for display in [FHD, UHD, Some((3440, 1440)), None] {
                assert_eq!(recommended(display, vram, true), pick("series-s", "1920x1080", "quality", false), "{vram} {display:?}");
            }
        }
    }

    #[test]
    fn a_4_gb_card_gets_low() {
        for display in [FHD, QHD, UHD, None] {
            assert_eq!(recommended(display, 3.9, true), pick("low", "1920x1080", "performance", false), "{display:?}");
        }
    }

    #[test]
    fn low_turns_the_title_down_and_every_other_level_takes_it_back() {
        let low = graphics_lines(by_id("low").unwrap(), 3.9);
        for (k, v) in LOW_GRAPHICS {
            assert!(PS5_PRO_GRAPHICS.iter().any(|(pk, _)| pk == k), "{k}: the other levels would leave it at low");
            assert!(low.contains(&(k, v)), "{k}");
            assert!(graphics_lines(by_id("series-s").unwrap(), 5.8).contains(&(k, "default")), "{k}");
        }
        assert_eq!(low.iter().filter(|(_, v)| *v != "default").count(), LOW_GRAPHICS.len());
        for k in ["lighting_quality", "global_illumination_quality", "reflection_quality"] {
            assert!(low.contains(&(k, "default")), "{k} at low flickers");
        }
        assert_eq!(texture_detail("low", false), SAFER_TEXTURES);
        for id in ["series-s", "series-x", "ps5-pro", ""] {
            assert_eq!((texture_detail(id, false), texture_detail(id, true)), ("default", SAFER_TEXTURES), "{id}");
        }
    }

    #[test]
    fn the_presets_go_from_the_lightest_to_ps5_pro() {
        assert_eq!(
            PRESETS.each_ref().map(|p| (p.id, p.console)),
            [("gtx", "series-s"), ("low", "series-s"), ("series-s", "series-s"), ("series-x", "series-x"), ("ps5-pro", "series-x")]
        );
        // A preset picked before 0.5.0 stays the level it had.
        for (old, now) in [("laptop", "series-s"), ("series-x-4k", "series-x"), ("ps5-pro", "ps5-pro")] {
            assert_eq!(by_id(old).unwrap().id, now);
        }
        assert_eq!(by_id("other"), None);
    }

    #[test]
    fn a_mode_and_frame_generation_are_written_only_where_picked() {
        let [gtx, _, s, _, pro] = &PRESETS;
        assert_eq!(title_lines(gtx, true, 3.9, false, Some("performance"), Some(true), None), [
            ("upscaler", "fsr"),
            ("upscaler_mode", "performance"),
            ("frame_generation", "2x"),
            ("frame_generator", "fsr"),
        ]);
        assert_eq!(texture_detail_for("gtx", false, 3.9), SAFER_TEXTURES);
        assert_eq!(texture_detail_for("gtx", false, 5.9), "default");
        assert_eq!(vram_limit("gtx", 3.9), "80%");
        assert_eq!(vram_limit("gtx", 5.9), "off");
        assert_eq!(vram_limit("ps5-pro", 7.8), "off");
        let gtx_4g = crate::hw::Hardware { gpu: "NVIDIA GeForce GTX 1650".into(), vram_gb: 3.9, nvidia: true, ..Default::default() };
        assert_eq!(recommended_for_gpu(FHD, &gtx_4g), pick("gtx", "1280x720", "performance", true));
        let gtx_6g = crate::hw::Hardware { gpu: "NVIDIA GeForce GTX 1660 SUPER".into(), vram_gb: 5.9, nvidia: true, ..Default::default() };
        assert_eq!(recommended_for_gpu(FHD, &gtx_6g), pick("gtx", "1920x1080", "performance", true));
        let rtx_4060 = crate::hw::Hardware { gpu: "NVIDIA GeForce RTX 4060 Laptop GPU".into(), vram_gb: 7.8, nvidia: true, framegen: true, ..Default::default() };
        assert_eq!(recommended_for_gpu(QHD, &rtx_4060), pick("ps5-pro", "2560x1440", "performance", true));
        assert_eq!(title_lines(s, true, 5.8, true, None, None, None), [("upscaler", "dlss")]);
        for m in MODES {
            for p in &PRESETS {
                assert!(title_lines(p, true, 7.8, true, mode(m), None, None).contains(&("upscaler_mode", m)), "{m} with {}", p.id);
            }
            let taken = vcrr_game::settings::SETTINGS.iter().find(|s| s.key == "upscaler_mode").unwrap();
            assert!(taken.choices.iter().any(|c| c.text.eq_ignore_ascii_case(m)), "{m}");
        }
        assert_eq!(mode("potato"), None);
        assert_eq!(title_lines(s, true, 5.8, true, None, Some(false), None), [("upscaler", "dlss"), ("frame_generation", "off")]);
        assert_eq!(title_lines(pro, true, 7.8, true, None, Some(true), None), [("upscaler", "dlss-rr"), ("frame_generation", "2x"), ("frame_generator", "dlss")]);
        assert_eq!(title_lines(pro, false, 7.8, false, None, Some(true), None), [("upscaler", "fsr"), ("frame_generation", "2x"), ("frame_generator", "fsr")]);
        // Non-RTX-40+ NVIDIA cards (RTX 20/30, GTX) use FSR 3.1 2x frame generation instead of DLSS.
        assert_eq!(title_lines(pro, true, 7.8, false, None, Some(true), None), [("upscaler", "dlss-rr"), ("frame_generation", "2x"), ("frame_generator", "fsr")]);
    }

    #[test]
    fn ray_reconstruction_comes_with_every_level_but_low_from_8_gb() {
        let upscaler = |id, nvidia, vram| title_lines(by_id(id).unwrap(), nvidia, vram, true, None, None, None)[0].1;
        for (id, small, big) in [("low", "dlss", "dlss"), ("series-s", "dlss", "dlss-rr"), ("series-x", "dlss", "dlss-rr"), ("ps5-pro", "dlss-rr", "dlss-rr")] {
            assert_eq!([upscaler(id, true, 0.0), upscaler(id, true, 5.8)], [small; 2], "{id}");
            assert_eq!([upscaler(id, true, 7.8), upscaler(id, true, 15.7)], [big; 2], "{id}");
            assert_eq!(upscaler(id, false, 15.7), "fsr", "{id}");
        }
    }

    #[test]
    fn ray_reconstruction_picked_on_or_off_stays_with_every_level() {
        for p in &PRESETS {
            for vram in [3.9, 7.8, 15.7] {
                let upscaler = |nvidia, rr| title_lines(p, nvidia, vram, true, None, None, rr)[0].1;
                assert_eq!([upscaler(true, Some(true)), upscaler(true, Some(false))], ["dlss-rr", "dlss"], "{} {vram}", p.id);
                let expected = if p.id == "gtx" { "fsr" } else { dlss(reconstructs(p, true, vram)) };
                assert_eq!(upscaler(true, None), expected, "{} {vram}", p.id);
                assert_eq!([Some(true), Some(false), None].map(|rr| upscaler(false, rr)), ["fsr"; 3], "{} {vram}", p.id);
            }
        }
    }

    #[test]
    fn every_size_the_launcher_offers_is_one_the_game_takes() {
        let taken = vcrr_game::settings::SETTINGS.iter().find(|s| s.key == "resolution").unwrap();
        for size in crate::options::RESOLUTIONS {
            assert!(taken.choices.iter().any(|c| c.text == size), "{size}: the game would run at its own 3840x2160");
        }
        let offered = |display, vram| sizes(display, recommended(display, vram, true).resolution);
        assert_eq!(offered(QHD, 7.8), ["1920x1080", "2560x1440", "3840x2160"]);
        assert_eq!(offered(Some((2560, 1600)), 7.8), ["1920x1080", "2560x1440", "2560x1600", "3840x2160"]);
        assert_eq!(offered(Some((2560, 1600)), 5.8), ["1920x1080", "1920x1200", "2560x1440", "2560x1600", "3840x2160"]);
        assert_eq!(offered(Some((2880, 1800)), 7.8), ["1920x1080", "2560x1440", "2560x1600", "3840x2160"]);
        assert_eq!(offered(Some((1280, 720)), 7.8)[0], "1280x720");
        assert_eq!(offered(None, 7.8).len(), 3);
        for display in [None, FHD, QHD, UHD, Some((3440, 1440)), Some((2560, 1080)), Some((1234, 567))] {
            for vram in [0.0, 3.9, 5.8, 7.8, 15.7] {
                assert!(offered(display, vram).contains(&recommended(display, vram, true).resolution), "{display:?} {vram}: what is filled in is on the page");
            }
        }
    }

    #[test]
    fn every_line_of_a_level_is_one_the_title_takes() {
        for (key, value) in PS5_PRO_GRAPHICS.iter().chain(PS5_PRO_TRIMMED).chain(LOW_GRAPHICS).chain(GTX_GRAPHICS) {
            let s = vcrr_game::settings::SETTINGS.iter().find(|s| s.key == *key).unwrap_or_else(|| panic!("{key} is not a setting"));
            assert_eq!(s.page, vcrr_game::settings::Page::Untested, "{key}");
            let named = s.choices.iter().any(|c| c.text.eq_ignore_ascii_case(value));
            let numbered = value.parse::<f64>().is_ok_and(|n| s.choices.is_empty() || s.choices.iter().any(|c| c.value == n));
            assert!(named || numbered, "{key} = {value}: not one of {:?}", s.choices.iter().map(|c| c.text).collect::<Vec<_>>());
        }
    }

    #[test]
    fn leaving_ps5_pro_takes_every_line_back_to_the_title_s_own() {
        let x = graphics_lines(by_id("series-x").unwrap(), 16.0);
        assert_eq!(x.len(), PS5_PRO_GRAPHICS.len());
        assert!(x.iter().all(|(_, v)| *v == "default"));
        assert!(graphics_lines(by_id("ps5-pro").unwrap(), 16.0).contains(&("bvh_quality", "ultra")));
    }

    #[test]
    fn ps5_pro_fits_an_8_gb_card_by_trimming_what_holds_memory() {
        let pro = by_id("ps5-pro").unwrap();
        let lines = graphics_lines(pro, 7.8);
        for (k, v) in PS5_PRO_TRIMMED {
            assert!(lines.contains(&(k, v)), "{k}");
        }
        assert!(lines.contains(&("rt_dynamic_shadows", "on")), "the lighting stays");
        // 12 GB and up, or not known: the full set.
        for vram in [11.9, 12.0, 24.0, 0.0] {
            assert_eq!(graphics_lines(pro, vram), PS5_PRO_GRAPHICS.to_vec(), "{vram}");
        }
        // Other presets never trim.
        assert!(PRESETS.iter().filter(|p| p.id != "ps5-pro").all(|p| !trimmed(p, 4.0)));
    }

    /// Every preset takes the heavy lines no preset sets back to `default`, each a real
    /// setting of the title, and the unclamped raymarch too (through the PS5 Pro list).
    #[test]
    fn every_preset_resets_left_behind_heavy_lines() {
        for p in &PRESETS {
            let lines = untested_lines(p, 8.0);
            for (k, v) in PRESET_RESETS {
                assert!(lines.contains(&(k, v)), "{} {k}", p.id);
                assert!(vcrr_game::settings::SETTINGS.iter().any(|s| s.key == *k), "{k} is a title setting");
            }
            let raymarch = lines.iter().find(|(k, _)| *k == "volumetrics_raymarch_resolution_unclamped").unwrap();
            assert_eq!(raymarch.1 == "default", p.id != "ps5-pro", "{}", p.id);
            let mut keys: Vec<_> = lines.iter().map(|(k, _)| *k).collect();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), lines.len(), "{} writes a line once", p.id);
        }
    }

    #[test]
    fn a_preset_of_before_ray_reconstruction_gets_it_once_updated() {
        // "laptop", "series-x-4k" and "ps5-pro" are names 0.4.3 saved, all with plain DLSS.
        for (id, small, big) in [("laptop", None, Some("dlss-rr")), ("series-x-4k", None, Some("dlss-rr")), ("ps5-pro", Some("dlss-rr"), Some("dlss-rr")), ("low", None, None)] {
            let p = by_id(id).unwrap();
            assert_eq!(moved_upscaler(p, true, 6.0, Some("dlss")), small, "{id}");
            assert_eq!(moved_upscaler(p, true, 8.0, Some("dlss")), big, "{id}");
            assert_eq!(moved_upscaler(p, false, 16.0, Some("dlss")), None, "{id}");
            for chosen in [None, Some("default"), Some("fsr"), Some("xess"), Some("off"), Some("dlss-rr")] {
                assert_eq!(moved_upscaler(p, true, 8.0, chosen), None, "{id} {chosen:?}");
            }
        }
    }

    #[test]
    fn no_preset_darkens_the_water_and_an_update_takes_the_old_line_back() {
        for p in &PRESETS {
            for vram in [3.9, 7.8, 16.0] {
                assert!(!graphics_lines(p, vram).contains(&("shadow_soft_shadows", "low")), "{} {vram}", p.id);
            }
        }
        let (pro, low, x) = (by_id("ps5-pro").unwrap(), by_id("low").unwrap(), by_id("series-x").unwrap());
        assert_eq!(moved_soft_shadows(pro, 7.8, Some("low")), Some("high"));
        assert_eq!(moved_soft_shadows(low, 3.9, Some("Low")), Some("medium"));
        assert_eq!(moved_soft_shadows(x, 7.8, Some("low")), None, "that preset never wrote it");
        for chosen in [None, Some("default"), Some("medium"), Some("high"), Some("ultra")] {
            assert_eq!(moved_soft_shadows(pro, 7.8, chosen), None, "{chosen:?}");
        }
    }
}
