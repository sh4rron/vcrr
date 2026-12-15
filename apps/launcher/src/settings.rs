//! The launcher's own settings, kept as `settings.json` in its data folder. What the game starts
//! with lives where `series-s.cmd` and `series-x.cmd` read it (`options.ini`, the title's
//! `settings.ini`); this file only holds the launcher's choices.

use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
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
    /// Keep the game's intro video (the `.cmd` files' `-Intro`).
    pub intro: bool,
    /// Crash Guard's safer settings are on (Series S and textures a level down).
    pub safer: bool,
    /// The first-run setup was finished.
    pub wizard_done: bool,
    /// BLAKE3 of the `vcrr.exe` last started: another one means an update.
    pub vcrr_hash: Option<String>,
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
}
