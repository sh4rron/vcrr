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
    /// The console the game sees: "series-s" or "series-x" (as `series-s.cmd` / `series-x.cmd`).
    pub console: String,
    /// Display mode passed to `VCRR_DISPLAY_MODE`: "borderless" (default) or "windowed".
    pub display_mode: String,
    /// Keep the game's intro video (the `.cmd` files' `-Intro`).
    pub intro: bool,
    /// Crash Guard's safer settings are on (Series S and textures a level down).
    pub safer: bool,
    /// Closing the launcher hides it to the Windows system tray so chat notifications still arrive.
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    /// Enable HDR output (`VCRR_HDR=1`; also activates live RenoDX/RenoDRT controls in F10).
    pub hdr: bool,
    /// Optional comma-separated Store IDs passed via `VCRR_OWNED` for owned durable add-ons.
    pub owned_ids: String,
    /// The first-run setup was finished.
    pub wizard_done: bool,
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
            console: String::new(),
            display_mode: String::new(),
            intro: false,
            safer: false,
            close_to_tray: true,
            hdr: false,
            owned_ids: String::new(),
            wizard_done: false,
            vcrr_hash: None,
        }
    }
}

impl Settings {
    pub fn load(data: &Path) -> Settings {
        let mut s: Settings = std::fs::read_to_string(data.join("settings.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        if s.console != "series-x" {
            s.console = "series-s".into();
        }
        s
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
            r#"{"language":"id","theme":"dark","preset":"laptop","preset_pending":false,"console":"series-x","intro":false,"safer":false,"wizard_done":true,"vcrr_hash":"oldhash"}"#,
        )
        .unwrap();
        let loaded = Settings::load(dir.path());
        assert_eq!(loaded.language, "id");
        assert_eq!(loaded.console_arg(), "series-x");
        assert_eq!(loaded.display_mode_arg(), "borderless");
        assert!(loaded.close_to_tray);
        assert!(!loaded.hdr);
        assert_eq!(loaded.owned_ids_arg(), None);
        assert!(loaded.wizard_done);
        assert_eq!(loaded.vcrr_hash.as_deref(), Some("oldhash"));
    }

    #[test]
    fn normalizes_owned_store_ids_for_env() {
        let mut s = Settings::default();
        assert_eq!(s.owned_ids_arg(), None);
        s.owned_ids = " 9n123abc , 9p456def; invalid-id \n 9q789ghi ".into();
        assert_eq!(s.owned_ids_arg().as_deref(), Some("9N123ABC,9P456DEF,9Q789GHI"));
    }
}
