//! The launcher's own settings, kept as `settings.json` in its data folder. What the game starts
//! with lives where `series-s.cmd` and `series-x.cmd` read it (`options.ini`, the title's
//! `settings.ini`); this file only holds the launcher's choices.

use std::path::Path;

use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// A language code ("en", "id", ...), "auto" for Windows' display language, or empty: English.
    pub language: String,
    /// "system", "light" or "dark" ("" is "dark", the default).
    pub theme: String,
    /// The preset picked last (`presets::PRESETS`), "" before the first pick.
    pub preset: String,
    /// The preset's lines are not in the title's `settings.ini` yet (its folder was not known
    /// when it was picked): written at the next chance.
    pub preset_pending: bool,
    /// The upscaler mode (`presets::MODES`) and frame generation picked before the title had a
    /// `settings.ini`: written with the pending preset. Empty and `None` once they are there.
    pub pending_mode: String,
    pub pending_framegen: Option<bool>,
    /// DLSS Ray Reconstruction as the player picked it, "on" or "off", for whichever preset; "": the
    /// preset's own (`presets::reconstructs`).
    pub ray_reconstruction: String,
    /// The console the game sees: "series-s" or "series-x" (as `series-s.cmd` / `series-x.cmd`).
    pub console: String,
    /// Runtime engine: "" (auto: Native on RTX 20+/modern GPUs, Classic otherwise), "native", or "classic".
    pub engine: String,
    /// Native shader pre-compilation mode: "" / "medium" (default: compute + drawn + frequent),
    /// "fast" (skip pre-compile, compile while playing), or "full" (compile all pipelines upfront).
    pub shader_compile: String,
    /// Display mode passed to `VCRR_DISPLAY_MODE`: "borderless" (default) or "windowed".
    pub display_mode: String,
    /// Keep the game's intro video (the `.cmd` files' `-Intro`).
    pub intro: bool,
    /// Crash Guard's safer settings are on (Series S and textures a level down).
    pub safer: bool,
    /// Closing the launcher hides it to the Windows system tray so chat notifications still arrive; off unless
    /// asked for.
    /// `close_to_tray` until 0.4.3, which wrote `true` for every player, asked for or not; a new
    /// name leaves that behind.
    #[serde(default)]
    pub hide_on_close: bool,
    /// Enable HDR output (`VCRR_HDR=1`; also activates live RenoDX/RenoDRT controls in F10).
    pub hdr: bool,
    /// Optional comma-separated Store IDs passed via `VCRR_OWNED` for owned durable add-ons.
    pub owned_ids: String,
    /// Distant heat-haze distortion (`VCRR_HEAT_HAZE`; on by default, `false` passes `0`).
    #[serde(default = "default_true")]
    pub heat_haze: bool,
    /// Intel XeSS frame generation multiplier (`VCRR_XESS_FG`: "", "off", "2x", "3x", "4x").
    pub xess_fg: String,
    /// CPU core placement policy (`VCRR_CORES`: "", "fast", "tiers", "title", "spread", "free").
    pub core_placement: String,
    /// Route DualSense controller speaker audio to the pad (`VCRR_DS_SPEAKER`; off by default, `true` passes `1`).
    #[serde(default)]
    pub ds_speaker: bool,
    /// Enhanced Ray Reconstruction guides (`VCRR_RR_GUIDES`; on by default, `false` passes `0`).
    #[serde(default = "default_true")]
    pub rr_guides: bool,
    /// DLSS 5 neural rendering (`VCRR_DLSS5=1`; experimental, off by default).
    pub dlss5: bool,
    /// Optional custom folder for shader and pipeline caches (`VCRR_CACHE_DIR`); empty uses package `cache\`.
    pub cache_dir: String,
    /// The first-run setup was finished.
    pub wizard_done: bool,
    /// The upscaler of a preset picked before 0.5.0 was looked at (`presets::moved_upscaler`):
    /// done once, so plain DLSS chosen later stays.
    pub upscaler_moved: bool,
    /// The soft shadows of a preset picked before 0.6.0 were looked at (`presets::moved_soft_shadows`),
    /// once too.
    pub soft_shadows_moved: bool,
    /// BLAKE3 of the `vcrr.exe` last started: another one means an update.
    pub vcrr_hash: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: String::new(),
            theme: String::new(),
            preset: String::new(),
            preset_pending: false,
            pending_mode: String::new(),
            pending_framegen: None,
            ray_reconstruction: String::new(),
            console: String::new(),
            engine: String::new(),
            shader_compile: String::new(),
            display_mode: String::new(),
            intro: false,
            safer: false,
            hide_on_close: false,
            hdr: false,
            owned_ids: String::new(),
            heat_haze: true,
            xess_fg: String::new(),
            core_placement: String::new(),
            ds_speaker: false,
            rr_guides: true,
            dlss5: false,
            cache_dir: String::new(),
            wizard_done: false,
            upscaler_moved: false,
            soft_shadows_moved: false,
            vcrr_hash: None,
        }
    }
}

impl Settings {
    /// [`Settings::ray_reconstruction`], where it was picked.
    pub fn rr(&self) -> Option<bool> {
        match self.ray_reconstruction.as_str() {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        }
    }

    pub fn load(data: &Path) -> Settings {
        let mut s: Settings = std::fs::read_to_string(data.join("settings.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        // The names of before 0.5.0 (a preset held the output size too).
        s.preset = crate::presets::by_id(&s.preset).map(|p| p.id.to_owned()).unwrap_or_default();
        if s.console != "series-x" {
            s.console = "series-s".into();
        }
        s
    }

    /// Whether VCRR Native should be used instead of Classic.
    pub fn use_native(&self, native_available: bool, native_ready: bool) -> bool {
        if !native_available {
            return false;
        }
        match self.engine.as_str() {
            "native" => true,
            "classic" => false,
            _ => native_ready,
        }
    }

    /// The console `vcrr.exe` is started with, always given on its command line: Series S when
    /// it is picked or Crash Guard's safer settings are on, else Series X. Left out, `vcrr.exe`
    /// takes the F10 menu's own last choice, so a Series X picked here ran as Series S.
    pub fn console_arg(&self) -> &'static str {
        if self.console == "series-s" || self.safer { "series-s" } else { "series-x" }
    }

    /// The `VCRR_DISPLAY_MODE` value passed to `vcrr.exe`: borderless fullscreen by default, or windowed.
    pub fn display_mode_arg(&self) -> &'static str {
        if self.display_mode == "windowed" { "windowed" } else { "borderless" }
    }

    /// Native shader compilation strategy: "fast", "medium" (default), or "full".
    pub fn shader_compile_mode(&self) -> &'static str {
        match self.shader_compile.as_str() {
            "fast" => "fast",
            "full" => "full",
            _ => "medium",
        }
    }

    /// Normalized comma-separated Store IDs for `VCRR_OWNED`, or `None` when empty.
    pub fn owned_ids_arg(&self) -> Option<String> {
        let ids: Vec<String> = self
            .owned_ids
            .split(|c: char| c == ',' || c == ';' || c.is_ascii_whitespace())
            .map(|id| id.trim().to_ascii_uppercase())
            .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric()))
            .collect();
        (!ids.is_empty()).then(|| ids.join(","))
    }

    /// `VCRR_XESS_FG` multiplier ("2", "3", "4") when enabled, else `None`.
    pub fn xess_fg_arg(&self) -> Option<&'static str> {
        match self.xess_fg.trim().to_ascii_lowercase().as_str() {
            "2" | "2x" => Some("2"),
            "3" | "3x" => Some("3"),
            "4" | "4x" => Some("4"),
            _ => None,
        }
    }

    /// `VCRR_CORES` policy when set to a non-default mode, else `None` (uses runtime default `fast`).
    pub fn core_placement_arg(&self) -> Option<&'static str> {
        match self.core_placement.trim().to_ascii_lowercase().as_str() {
            "tiers" => Some("tiers"),
            "title" => Some("title"),
            "spread" => Some("spread"),
            "free" => Some("free"),
            _ => None,
        }
    }

    /// Active cache folder: custom `cache_dir` when set, else the package's default `cache\` folder.
    pub fn cache_folder(&self, default_cache: std::path::PathBuf) -> std::path::PathBuf {
        let trimmed = self.cache_dir.trim();
        if trimmed.is_empty() {
            default_cache
        } else {
            std::path::PathBuf::from(trimmed)
        }
    }

    pub fn save(&self, data: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(data)?;
        let tmp = data.join("settings.json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(tmp, data.join("settings.json"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_fills_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let fresh = Settings::load(dir.path());
        assert_eq!((fresh.console.as_str(), fresh.language.as_str()), ("series-s", ""));
        let mut s = fresh.clone();
        s.console = "series-x".into();
        s.preset = "series-x".into();
        s.save(dir.path()).unwrap();
        assert_eq!(Settings::load(dir.path()), s);
    }

    #[test]
    fn the_console_picked_is_always_named_so_the_f10_menus_old_choice_cannot_win() {
        let mut s = Settings { console: "series-x".into(), ..Settings::default() };
        assert_eq!(s.console_arg(), "series-x");
        s.safer = true;
        assert_eq!(s.console_arg(), "series-s");
        s = Settings { console: "series-s".into(), ..Settings::default() };
        assert_eq!(s.console_arg(), "series-s");
    }

    #[test]
    fn display_mode_defaults_to_borderless_and_accepts_windowed() {
        let mut s = Settings::default();
        assert_eq!(s.display_mode_arg(), "borderless");
        s.display_mode = "windowed".into();
        assert_eq!(s.display_mode_arg(), "windowed");
        s.display_mode = "borderless".into();
        assert_eq!(s.display_mode_arg(), "borderless");
    }

    #[test]
    fn loads_v030_settings_json_without_new_fields() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("settings.json"),
            r#"{"language":"id","theme":"dark","preset":"laptop","preset_pending":false,"console":"series-x","intro":false,"safer":false,"wizard_done":true,"close_to_tray":true,"vcrr_hash":"oldhash"}"#,
        )
        .unwrap();
        let loaded = Settings::load(dir.path());
        assert_eq!(loaded.language, "id");
        assert_eq!(loaded.console_arg(), "series-x");
        // The preset of an older launcher is the level it had, with nothing waiting to be written.
        assert_eq!((loaded.preset.as_str(), loaded.pending_mode.as_str(), loaded.pending_framegen), ("series-s", "", None));
        assert_eq!(loaded.display_mode_arg(), "borderless");
        // The close button closes the launcher unless the tray is asked for, also after 0.4.3.
        assert!(!loaded.hide_on_close);
        assert!(!loaded.hdr);
        assert_eq!(loaded.owned_ids_arg(), None);
        assert!(loaded.heat_haze);
        // Calls stay off the controller unless its speaker is asked for.
        assert!(!loaded.ds_speaker);
        assert!(loaded.rr_guides);
        assert_eq!(loaded.xess_fg_arg(), None);
        assert_eq!(loaded.core_placement_arg(), None);
        assert_eq!(
            loaded.cache_folder(std::path::PathBuf::from(r"E:\VCRR\cache")),
            std::path::PathBuf::from(r"E:\VCRR\cache")
        );
        assert!(loaded.wizard_done);
        assert!(!loaded.upscaler_moved);
        assert!(!loaded.soft_shadows_moved);
        assert_eq!(loaded.vcrr_hash.as_deref(), Some("oldhash"));
    }

    #[test]
    fn v050_toggles_and_cache_folder_normalize_cleanly() {
        let mut s = Settings::default();
        s.xess_fg = "3x".into();
        s.core_placement = "spread".into();
        s.cache_dir = r" E:\FastCache ".into();
        assert_eq!(s.xess_fg_arg(), Some("3"));
        assert_eq!(s.core_placement_arg(), Some("spread"));
        assert_eq!(
            s.cache_folder(std::path::PathBuf::from(r"E:\VCRR\cache")),
            std::path::PathBuf::from(r"E:\FastCache")
        );
        s.xess_fg = "off".into();
        s.core_placement = "fast".into();
        assert_eq!(s.xess_fg_arg(), None);
        assert_eq!(s.core_placement_arg(), None);
    }

    #[test]
    fn normalizes_owned_store_ids_for_env() {
        let mut s = Settings::default();
        assert_eq!(s.owned_ids_arg(), None);
        s.owned_ids = " 9n123abc , 9p456def; invalid-id \n 9q789ghi ".into();
        assert_eq!(s.owned_ids_arg().as_deref(), Some("9N123ABC,9P456DEF,9Q789GHI"));
    }

    #[test]
    fn ray_reconstruction_is_the_presets_own_until_picked() {
        let read = |json: &str| serde_json::from_str::<Settings>(json).unwrap().rr();
        assert_eq!(read(r#"{"preset": "ps5-pro"}"#), None, "settings of before 0.6.0");
        assert_eq!(read(r#"{"ray_reconstruction": "on"}"#), Some(true));
        assert_eq!(read(r#"{"ray_reconstruction": "off"}"#), Some(false));
    }
}
