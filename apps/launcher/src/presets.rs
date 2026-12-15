//! The presets: which console the game sees (`--console`, as `series-s.cmd` and `series-x.cmd`
//! pick it), the output size (`resolution` in `options.ini`) and the upscaler lines of the
//! title's `settings.ini`. Picked by the card's video memory and whether this is a laptop:
//! Series S at 1080p with DLSS Quality for laptops and 8 GB cards, Series S at 1440p for 10 to
//! 12 GB, Series X from 16 GB (`docs/recommended-settings.md`).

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
    /// The least video memory it is for, in GB (for the "needs" note).
    pub min_vram_gb: u32,
}

pub const PRESETS: [Preset; 4] = [
    Preset { id: "laptop", console: "series-s", resolution: "1920x1080", upscaler_mode: "quality", framegen: false, min_vram_gb: 6 },
    Preset { id: "series-s", console: "series-s", resolution: "2560x1440", upscaler_mode: "quality", framegen: false, min_vram_gb: 10 },
    Preset { id: "series-x", console: "series-x", resolution: "2560x1440", upscaler_mode: "quality", framegen: true, min_vram_gb: 16 },
    Preset { id: "series-x-4k", console: "series-x", resolution: "3840x2160", upscaler_mode: "performance", framegen: true, min_vram_gb: 16 },
];

pub fn by_id(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

/// The preset for this PC. Drivers report a little under a card's size (an 8 GB card as about
/// 7.8), so the bounds sit well under the sizes they stand for.
pub fn recommended(vram_gb: f64, laptop: bool) -> &'static str {
    if vram_gb < 9.0 || (laptop && vram_gb < 13.5) {
        "laptop"
    } else if vram_gb < 15.0 {
        "series-s"
    } else {
        "series-x"
    }
}

/// The upscaler a preset turns on: DLSS on NVIDIA cards, FSR on others.
pub fn upscaler(nvidia: bool) -> &'static str {
    if nvidia { "dlss" } else { "fsr" }
}

/// The `settings.ini` lines a preset writes (the `[picture]` section).
pub fn title_lines(p: &Preset, nvidia: bool, card_has_framegen: bool) -> Vec<(&'static str, &'static str)> {
    let mut lines = vec![("upscaler", upscaler(nvidia)), ("upscaler_mode", p.upscaler_mode)];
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
    fn recommendation_by_video_memory_and_laptop() {
        assert_eq!(recommended(7.8, false), "laptop");
        assert_eq!(recommended(11.8, true), "laptop");
        assert_eq!(recommended(11.8, false), "series-s");
        assert_eq!(recommended(15.7, false), "series-x");
        assert_eq!(recommended(15.7, true), "series-x");
        for id in ["laptop", "series-s", "series-x"] {
            assert!(by_id(id).is_some());
        }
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
    }

    #[test]
    fn every_resolution_is_one_options_ini_takes() {
        for p in PRESETS {
            assert!(crate::options::RESOLUTIONS.contains(&p.resolution), "{}", p.id);
        }
    }
}
