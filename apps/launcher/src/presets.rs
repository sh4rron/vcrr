//! The presets: which console the game sees (`--console`, as `series-s.cmd` and `series-x.cmd`
//! pick it), the output size (`resolution` in `options.ini`) and the upscaler lines of the
//! title's `settings.ini`. PS5 Pro is the one recommended from 8 GB of video memory: Series X at
//! the display's size with the title's own settings raised (`[untested]`, [`PS5_PRO_GRAPHICS`]).
//! Smaller cards get Series S at 1080p. The others stay to pick by hand, for more frames.

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Preset {
    pub id: &'static str,
    /// "series-s" or "series-x".
    pub console: &'static str,
    /// `options.ini`'s `resolution`.
    pub resolution: &'static str,
    /// `settings.ini`'s `upscaler_mode`.
    pub upscaler_mode: &'static str,
    /// Frame generation 2x (on cards that have it: RTX 40 and later).
    pub framegen: bool,
    /// The least video memory it was made to run on, in GB. Every card may pick it all the same.
    pub min_vram_gb: u32,
    /// The video memory it is made for, in GB (for the "recommended" note); below it, down to
    /// [`Preset::min_vram_gb`], it is trimmed to fit ([`for_display`], [`graphics_lines`]).
    pub recommended_vram_gb: u32,
}

/// In the order they are shown: the lightest first.
pub const PRESETS: [Preset; 5] = [
    Preset { id: "laptop", console: "series-s", resolution: "1920x1080", upscaler_mode: "quality", framegen: false, min_vram_gb: 6, recommended_vram_gb: 6 },
    Preset { id: "series-s", console: "series-s", resolution: "2560x1440", upscaler_mode: "quality", framegen: false, min_vram_gb: 8, recommended_vram_gb: 8 },
    Preset { id: "series-x", console: "series-x", resolution: "2560x1440", upscaler_mode: "quality", framegen: true, min_vram_gb: 8, recommended_vram_gb: 8 },
    Preset { id: "series-x-4k", console: "series-x", resolution: "3840x2160", upscaler_mode: "performance", framegen: true, min_vram_gb: 12, recommended_vram_gb: 12 },
    // The display's own size ([`for_display`]), DLSS Balanced and the title's settings raised
    // past the Series X ones ([`PS5_PRO_GRAPHICS`]).
    Preset { id: "ps5-pro", console: "series-x", resolution: "2560x1440", upscaler_mode: "balanced", framegen: true, min_vram_gb: 8, recommended_vram_gb: 12 },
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
    ("shadow_particle_shadows", "on"), ("tree_tessellation_enabled", "on"), ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "2"), ("volumetrics_raymarch_resolution_unclamped", "on"), ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"), ("water_surface_wave_sim_quality", "high"), ("weapon_max_texture_quality", "medium"),
    ("map_msaa", "on"), ("vrs_enabled", "off"), ("timecycle_quality", "medium"), ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "low"), ("rt_lod_light_shadows", "on"), ("rt_dynamic_shadows", "on"),
    ("global_illumination_quality", "high"), ("reflection_quality", "high"), ("mirror_quality", "high"),
    ("directional_shadow_quality", "medium"), ("local_shadow_quality", "low"), ("shadow_soft_shadows", "low"),
    ("directional_screen_space_shadow_quality", "2"), ("async_compute_enabled", "off"),
];

/// What PS5 Pro trims below its recommended video memory: the lines that hold memory (the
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

/// Whether `p` runs trimmed on a card of `vram_gb` (0 when not known: not trimmed).
pub fn trimmed(p: &Preset, vram_gb: f64) -> bool {
    vram_gb > 0.0 && vram_gb + 0.6 < f64::from(p.recommended_vram_gb) && p.recommended_vram_gb > p.min_vram_gb
}

/// The `[untested]` lines a preset writes: the PS5 Pro values (trimmed below its recommended
/// video memory, [`PS5_PRO_TRIMMED`]), or `default` (the title's own, by the console picked) for
/// each of them, so leaving PS5 Pro takes them all back.
pub fn graphics_lines(p: &Preset, vram_gb: f64) -> Vec<(&'static str, &'static str)> {
    let trim = trimmed(p, vram_gb);
    PS5_PRO_GRAPHICS
        .iter()
        .map(|&(k, v)| {
            if p.id != "ps5-pro" {
                return (k, "default");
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
];

/// [`graphics_lines`] and [`PRESET_RESETS`]: every `[untested]` line a picked preset writes.
pub fn untested_lines(p: &Preset, vram_gb: f64) -> Vec<(&'static str, &'static str)> {
    let mut lines = graphics_lines(p, vram_gb);
    lines.extend(PRESET_RESETS.iter().filter(|(k, _)| !lines.iter().any(|(l, _)| l == k)).copied().collect::<Vec<_>>());
    lines
}

pub fn by_id(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

/// `p` for a display of `display` (its pixels, if known). The laptop preset renders about 720p:
/// on a 2560x1440 display it outputs 2560x1440 with DLSS Performance (the same 1280x720 render)
/// instead of 1920x1080 with Quality, which Windows stretches over the display, blurred. Measured
/// on an 8 GB laptop card, Series X: 21.1 fps against 21.9 (medians of minutes 2 to 7), and a
/// visibly sharper picture.
pub fn for_display(p: &Preset, display: Option<(u32, u32)>, vram_gb: f64) -> Preset {
    let mut p = p.clone();
    if p.id == "ps5-pro" {
        // The display's own size when options.ini has it, else 1440p.
        let own = display.map(|(w, h)| format!("{w}x{h}"));
        if let Some(r) = own.and_then(|own| crate::options::RESOLUTIONS.iter().find(|r| **r == own)) {
            p.resolution = *r;
        }
        // Below 12 GB: at most 1440p out, rendered at DLSS Performance (smaller targets).
        if trimmed(&p, vram_gb) {
            if p.resolution == "3840x2160" {
                p.resolution = "2560x1440";
            }
            p.upscaler_mode = "performance";
        }
    }
    if p.id == "laptop" && display == Some((2560, 1440)) {
        p.resolution = "2560x1440";
        p.upscaler_mode = "performance";
    }
    p
}

/// The presets, each for this display ([`for_display`]).
pub fn all_for_display(display: Option<(u32, u32)>, vram_gb: f64) -> Vec<Preset> {
    PRESETS.iter().map(|p| for_display(p, display, vram_gb)).collect()
}

/// The preset for this PC: PS5 Pro on every card with the memory for it (trimmed below 12 GB,
/// [`trimmed`]). Drivers report a little under a card's size (an 8 GB card as about 7.8), so
/// the bound sits under 8. Not known (0): the lightest.
pub fn recommended(vram_gb: f64) -> &'static str {
    if vram_gb < 7.4 { "laptop" } else { "ps5-pro" }
}

/// The upscaler a preset turns on: DLSS on NVIDIA cards, FSR on others.
pub fn upscaler(nvidia: bool) -> &'static str {
    if nvidia { "dlss" } else { "fsr" }
}

/// The `settings.ini` lines a preset writes (the `[picture]` section).
pub fn title_lines(p: &Preset, nvidia: bool, card_has_framegen: bool) -> Vec<(&'static str, &'static str)> {
    // PS5 Pro's own picture has ray-traced reflections denoised by its upscaler: Ray Reconstruction is that on
    // NVIDIA, for 2% of the fps (RTX 4060 Laptop).
    let upscaler = if nvidia && p.id == "ps5-pro" { "dlss-rr" } else { upscaler(nvidia) };
    let mut lines = vec![("upscaler", upscaler), ("upscaler_mode", p.upscaler_mode)];
    lines.push(("frame_generation", if p.framegen && card_has_framegen { "2x" } else { "off" }));
    if p.framegen && card_has_framegen {
        lines.push(("frame_generator", if nvidia { "dlss" } else { "fsr" }));
    }
    lines
}

/// Crash Guard's safer settings: Series S (smaller pools) and streamed textures a level coarser
/// (`texture_detail`, an option of the F10 menu).
pub const SAFER_TEXTURES: &str = "1 level down";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_laptop_preset_outputs_a_1440p_display_s_own_size_at_the_same_render_size() {
        let laptop = by_id("laptop").unwrap();
        let fitted = for_display(laptop, Some((2560, 1440)), 16.0);
        assert_eq!((fitted.resolution, fitted.upscaler_mode), ("2560x1440", "performance"));
        // 1080p, ultrawide, 16:10 and unknown displays keep it as it is; other presets too.
        for display in [Some((1920, 1080)), Some((3440, 1440)), Some((2560, 1600)), None] {
            assert_eq!(&for_display(laptop, display, 16.0), laptop, "{display:?}");
        }
        let series_s = by_id("series-s").unwrap();
        assert_eq!(&for_display(series_s, Some((2560, 1440)), 16.0), series_s);
        assert!(all_for_display(Some((2560, 1440)), 16.0).iter().all(|p| crate::options::RESOLUTIONS.contains(&p.resolution)));
    }

    #[test]
    fn ps5_pro_is_recommended_wherever_it_fits() {
        for vram in [7.8, 11.8, 15.7, 31.5] {
            assert_eq!(recommended(vram), "ps5-pro", "{vram}");
        }
        for vram in [0.0, 3.9, 5.8] {
            assert_eq!(recommended(vram), "laptop", "{vram}");
        }
    }

    #[test]
    fn the_presets_go_from_the_lightest_to_ps5_pro() {
        assert_eq!(PRESETS.each_ref().map(|p| p.id), ["laptop", "series-s", "series-x", "series-x-4k", "ps5-pro"]);
        let asks = |id| by_id(id).unwrap().recommended_vram_gb;
        assert!(asks("series-s") <= by_id("ps5-pro").unwrap().min_vram_gb, "a lighter preset asks for no more than PS5 Pro runs on");
        assert_eq!(PRESETS.each_ref().map(|p| asks(p.id)), [6, 8, 8, 12, 12], "1440p from 8 GB, 4K from 12");
    }

    #[test]
    fn frame_generation_only_where_the_card_has_it() {
        let x = by_id("series-x").unwrap();
        assert!(title_lines(x, true, true).contains(&("frame_generation", "2x")));
        assert!(title_lines(x, true, false).contains(&("frame_generation", "off")));
        let laptop = by_id("laptop").unwrap();
        assert_eq!(
            title_lines(laptop, true, true),
            vec![("upscaler", "dlss"), ("upscaler_mode", "quality"), ("frame_generation", "off")]
        );
        assert_eq!(title_lines(laptop, false, false)[0], ("upscaler", "fsr"));
        let pro = PRESETS.iter().find(|p| p.id == "ps5-pro").unwrap();
        assert_eq!(title_lines(pro, true, false)[0], ("upscaler", "dlss-rr"));
        assert_eq!(title_lines(pro, false, false)[0], ("upscaler", "fsr"));
    }

    #[test]
    fn every_size_the_launcher_offers_is_one_the_game_takes() {
        let taken = vcrr_game::settings::SETTINGS.iter().find(|s| s.key == "resolution").unwrap();
        for size in crate::options::RESOLUTIONS {
            assert!(taken.choices.iter().any(|c| c.text == size), "{size}: the game would run at its own 3840x2160");
        }
        let pro = by_id("ps5-pro").unwrap();
        let fitted = for_display(pro, Some((2560, 1600)), 7.8);
        assert_eq!((fitted.resolution, fitted.upscaler_mode), ("2560x1600", "performance"));
    }

    #[test]
    fn ps5_pro_runs_at_the_display_s_size_and_every_line_is_one_the_title_takes() {
        let pro = by_id("ps5-pro").unwrap();
        assert_eq!(for_display(pro, Some((3840, 2160)), 16.0).resolution, "3840x2160");
        assert_eq!(for_display(pro, Some((1920, 1080)), 16.0).resolution, "1920x1080");
        assert_eq!(for_display(pro, Some((1234, 567)), 16.0).resolution, "2560x1440");
        assert_eq!(pro.console, "series-x");
        for (key, value) in PS5_PRO_GRAPHICS {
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
    fn every_resolution_is_one_options_ini_takes() {
        for p in PRESETS {
            assert!(crate::options::RESOLUTIONS.contains(&p.resolution), "{}", p.id);
        }
    }

    #[test]
    fn ps5_pro_fits_an_8_gb_card_by_trimming_what_holds_memory() {
        let pro = by_id("ps5-pro").unwrap();
        assert_eq!((pro.min_vram_gb, pro.recommended_vram_gb), (8, 12));
        // 8 GB (as Windows reports a laptop 4060: 7.8): trimmed, at most 1440p, DLSS Performance.
        let small = for_display(pro, Some((3840, 2160)), 7.8);
        assert_eq!((small.resolution, small.upscaler_mode), ("2560x1440", "performance"));
        let lines = graphics_lines(pro, 7.8);
        for (k, v) in PS5_PRO_TRIMMED {
            assert!(lines.contains(&(k, v)), "{k}");
            let setting = vcrr_game::settings::SETTINGS.iter().find(|s| s.key == *k).unwrap();
            let ok = setting.choices.iter().any(|c| c.text.eq_ignore_ascii_case(v) || v.parse::<f64>().is_ok_and(|n| c.value == n));
            assert!(ok, "{k} = {v}");
        }
        assert!(lines.contains(&("rt_dynamic_shadows", "on")), "the lighting stays");
        // 12 GB and up, or not known: the full set.
        for vram in [11.9, 12.0, 24.0, 0.0] {
            assert_eq!(graphics_lines(pro, vram), PS5_PRO_GRAPHICS.to_vec(), "{vram}");
            assert_eq!(for_display(pro, Some((3840, 2160)), vram).upscaler_mode, "balanced", "{vram}");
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
}
