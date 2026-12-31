//! VCRR's launcher: a first-run setup (game folder, the libraries beside vcrr.exe, NVIDIA's
//! shader heap, the settings for this PC, graphics preparation), then one Play button.
//!
//! It starts `vcrr.exe` exactly as `package/bin/launch.ps1` does (`series-s.cmd` and
//! `series-x.cmd`, which keep working beside it): `vcrr run <game> --execute`, from the package
//! folder, with the switches `launch.ps1` sets from `options.ini`. The window is plain
//! HTML/CSS/JS in `ui/`; this side does the work and sends progress as events.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod checks;
mod dll_search;
mod dlss5;
mod errors;
mod fg;
mod game;
mod heap;
mod hw;
mod libs;
mod options;
mod places;
mod prepared;
mod presence;
mod presets;
mod progress;
mod reflex2;
mod report;
mod run;
mod saves;
mod settings;
mod title;
mod tray;
mod update;

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::places::Places;
use crate::settings::Settings;

struct App {
    places: Places,
    settings: Mutex<Settings>,
    hw: hw::Hardware,
    /// The last check of the game folder (hashing the executable takes a few seconds).
    game: Mutex<Option<game::GameCheck>>,
    /// BLAKE3 of vcrr.exe.
    vcrr_hash: Option<String>,
    /// BLAKE3 of vcrr-pack.exe (for Native shader pack staleness checks).
    vcrr_pack_hash: Option<String>,
    /// `vcrr translator-id` of the vcrr.exe beside the launcher (none from builds without it).
    translator: Option<String>,
    /// vcrr.exe changed since the last start (an update).
    updated: AtomicBool,
    /// A preparation's job (stopping it ends vcrr.exe).
    prepare: Mutex<Option<Arc<run::Job>>>,
    /// The player paused the preparation (its end is no error).
    prepare_paused: AtomicBool,
    /// The libraries are being fetched.
    fetching: AtomicBool,
    /// An update download/install is currently in flight (prevents duplicate clicks).
    updating: AtomicBool,
    /// The game runs.
    playing: AtomicBool,
    /// True once the player chose Quit from the tray menu or triggered an update restart.
    quitting: AtomicBool,
    /// Windows system tray icon + native toast/balloon notification handle.
    tray: Mutex<Option<tray::Tray>>,
    /// Where the Community page says to report presence while the game runs.
    presence: Mutex<Option<presence::Config>>,
    /// How the last game ended, kept for the window made again after it (the window is closed
    /// while the game runs, so WebView2 takes no memory or CPU from it).
    game_end: Mutex<Option<serde_json::Value>>,
}

type Res<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl App {
    fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    fn store(&self, s: Settings) -> Res<()> {
        s.save(&self.places.data).map_err(err)?;
        *self.settings.lock().unwrap() = s;
        Ok(())
    }

    /// `options.ini` and what `options.ps1` would refuse it for; a game folder an older package
    /// kept in `game-dir.txt` is taken when the file has none.
    fn options(&self) -> (options::Options, Vec<String>) {
        let (mut o, problems) = options::read(&self.places.options_ini());
        if o.game_dir.is_empty()
            && let Some(old) = options::legacy_game_dir(&self.places.here)
        {
            o.game_dir = old;
        }
        (o, problems)
    }

    fn game_dir(&self) -> Option<PathBuf> {
        Some(PathBuf::from(self.options().0.game_dir)).filter(|p| !p.as_os_str().is_empty())
    }

    fn game_exe(&self) -> Option<PathBuf> {
        self.game_dir().as_deref().and_then(game::find_exe)
    }

    fn data_folder(&self) -> PathBuf {
        self.options().0.data_folder(&self.places.here)
    }

    fn cache_folder(&self) -> PathBuf {
        self.settings().cache_folder(self.places.cache())
    }

    /// The title's `settings.ini`, once the game folder names the title.
    fn title_ini(&self) -> Option<PathBuf> {
        let dir = self.game_exe()?.parent()?.to_path_buf();
        let id = title::title_id(&dir)?;
        Some(title::settings_ini(&self.data_folder(), &id))
    }

    fn libs(&self) -> libs::Libs {
        libs::check(&self.places.bin)
    }

    /// `vcrr nv-profile`'s answer (reading needs no rights).
    fn heap(&self) -> heap::Heap {
        let Some(vcrr) = &self.places.vcrr else { return heap::Heap::Unknown };
        let mut args = vec!["nv-profile".into()];
        if self.places.native_available() {
            args.extend(["--exe".into(), "vcrr-game.exe".into()]);
        }
        match run::spawn(vcrr, &args, &self.places.here, &[]) {
            Ok((mut child, rx)) => {
                let text: Vec<String> = rx.iter().collect();
                let _ = child.wait();
                heap::parse(&text.join("\n"))
            }
            Err(_) => heap::Heap::Unknown,
        }
    }

    /// The switches `launch.ps1` starts vcrr.exe with, from `options.ini`.
    fn env(&self) -> Vec<(String, String)> {
        let (o, _) = self.options();
        let s = self.settings();
        let here = &self.places.here;
        let path = |p: PathBuf| p.to_string_lossy().into_owned();
        let mut env = vec![
            ("VCRR_CACHE_DIR".to_string(), path(self.cache_folder())),
            ("VCRR_DATA_DIR".to_string(), path(o.data_folder(here))),
            ("VCRR_DLSS_PATH".to_string(), path(self.places.bin.join("dlss"))),
            ("VCRR_FSR_PATH".to_string(), path(self.places.bin.join("fsr"))),
            ("VCRR_XESS_PATH".to_string(), path(self.places.bin.join("xess"))),
            ("VCRR_DISPLAY_MODE".to_string(), s.display_mode_arg().to_string()),
        ];
        env.extend(o.env());
        if s.hdr {
            env.push(("VCRR_HDR".into(), "1".into()));
        }
        if let Some(owned) = s.owned_ids_arg() {
            env.push(("VCRR_OWNED".into(), owned));
        }
        if !s.heat_haze {
            env.push(("VCRR_HEAT_HAZE".into(), "0".into()));
        }
        if let Some(xess_fg) = s.xess_fg_arg() {
            env.push(("VCRR_XESS_FG".into(), xess_fg.into()));
        }
        if let Some(cores) = s.core_placement_arg() {
            env.push(("VCRR_CORES".into(), cores.into()));
        }
        if s.ds_speaker {
            env.push(("VCRR_DS_SPEAKER".into(), "1".into()));
        }
        if !s.rr_guides {
            env.push(("VCRR_RR_GUIDES".into(), "0".into()));
        }
        if s.dlss5 && dlss5::installed(&self.places.bin) && dlss5::runs_on(self.hw.nvidia, hw::rtx_generation(&self.hw.gpu)) {
            env.push(("VCRR_DLSS5".into(), "1".into()));
        }
        // Reflex 2: Apply writes `frame_warp = on`; the warp runs through NVIDIA's late warp in bin\reflex2.
        // Frame Warp disables Streamline, so never pass VCRR_FRAME_WARP while frame generation is enabled.
        if reflex2::installed(&self.places.bin)
            && self.title_ini().is_some_and(|ini| reflex2::on(&ini) && !fg_active(&ini))
        {
            env.push(("VCRR_FRAME_WARP".into(), "ngx".into()));
        }
        // Frame generation pacing is the menu's (F10): Streamline by default on NVIDIA, which the
        // game picks itself, so the player can change it there.
        env
    }

    /// `vcrr run`'s arguments (`launch.ps1`'s), before the title's own.
    fn run_args(&self, exe: &Path) -> Vec<String> {
        let s = self.settings();
        let (o, _) = self.options();
        let mut a = vec!["run".to_string(), exe.to_string_lossy().into_owned(), "--execute".to_string()];
        a.extend(["--console".into(), s.console_arg().into()]);
        if o.stream_budget != "default" {
            a.extend(["--stream-budget".into(), o.stream_budget.clone()]);
        }
        a.push("--".into());
        if !s.intro {
            a.push("-skipToIIS".into());
        }
        a
    }

    fn use_native(&self) -> bool {
        self.settings().use_native(self.places.native_available(), self.hw.native_ready)
    }

    fn native_env(&self, game_dir: &Path) -> Vec<(String, String)> {
        let mut env = self.env();
        let (o, _) = self.options();
        let s = self.settings();
        let path = |p: PathBuf| p.to_string_lossy().into_owned();
        env.push(("VCRR_GAME_DIR".into(), path(game_dir.to_path_buf())));
        env.push(("VCRR_STREAMLINE_DIR".into(), path(self.places.bin.join("streamline"))));
        env.push(("VCRR_PC_RENDER_PACK".into(), path(self.cache_folder().join("render.pack"))));
        env.push(("VCRR_CONSOLE".into(), s.console_arg().into()));
        if s.intro {
            env.push(("VCRR_SKIP_INTRO".into(), "off".into()));
        } else {
            env.push(("VCRR_SKIP_INTRO".into(), "all".into()));
            env.push(("VCRR_SKIP_START".into(), "on".into()));
        }
        if o.stream_budget != "default" {
            env.push(("VCRR_STREAM_BUDGET_MB".into(), o.stream_budget.clone()));
        }
        if let Some(ini) = self.title_ini() {
            let is_off = |k: &str| title::get(&ini, k).is_some_and(|v| v.trim().eq_ignore_ascii_case("off"));
            let is_on = |k: &str| title::get(&ini, k).is_some_and(|v| v.trim().eq_ignore_ascii_case("on"));
            if is_off("lens_flares") {
                env.push(("VCRR_LENS_FLARE".into(), "0".into()));
            }
            if is_off("film_grain") {
                env.push(("VCRR_SCREEN_OVERLAY".into(), "0".into()));
            }
            if is_off("vignette") {
                env.push(("VCRR_VIGNETTE".into(), "0".into()));
                if !is_on("dark_edges") {
                    env.push(("VCRR_DARK_EDGES".into(), "0".into()));
                }
            }
            if is_off("weather_fix") {
                env.push(("VCRR_WEATHER_FIX".into(), "0".into()));
            }
            if s.hdr
                && title::get(&ini, "hdr_tonemap")
                    .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "renodx" | "renodrt"))
            {
                env.push(("VCRR_HDR".into(), "2".into()));
            }
            let menu = ini.with_file_name("menu_style.ini");
            if is_off("depth_of_field")
                || title::get(&menu, "depth_of_field").is_some_and(|v| v.trim().eq_ignore_ascii_case("off"))
            {
                env.push(("VCRR_DEPTH_OF_FIELD".into(), "0".into()));
            }
            if let Some(rt) = title::get(&menu, "rt_ultra").map(|v| v.trim().to_ascii_lowercase())
                && !rt.is_empty()
                && rt != "off"
            {
                env.push(("VCRR_RT_ULTRA".into(), rt));
            }
        }
        let prep_mode = match s.shader_compile_mode() {
            "fast" => "0",
            "full" => "1",
            _ => "medium",
        };
        env.push(("VCRR_PC_RENDER_PREPARE".into(), prep_mode.into()));
        if std::env::var_os("VCRR_MODS_DIR").is_none_or(|v| v.is_empty()) {
            env.push(("VCRR_MODS_DIR".into(), path(self.places.here.join("mods"))));
        }
        env
    }

    fn prepared(&self) -> prepared::State {
        let cache = self.cache_folder();
        if self.use_native() {
            return prepared::native_state(
                &cache,
                &self.places.vcrr_game(),
                self.vcrr_pack_hash.as_deref(),
                &self.places.data,
            );
        }
        prepared::state(&prepared::Seen {
            cache: &cache,
            vcrr: self.vcrr_hash.as_deref(),
            translator: self.translator.as_deref(),
            driver: &self.hw.driver,
            data: &self.places.data,
        })
    }

    /// True when Native mode has no compiled pipeline cache yet (first run, or after a
    /// driver/cache reset), so the launcher can warn the player before the game window opens.
    fn native_pipeline_cache_cold(&self) -> bool {
        const READY_BYTES: u64 = 10 << 20;
        let base = self.cache_folder().join("pipelines");
        !["pc", "pc-overlay"].iter().any(|sub| {
            base.join(sub)
                .join("pipelines.bin")
                .metadata()
                .is_ok_and(|m| m.len() >= READY_BYTES)
        })
    }

    /// Copies the saves aside (failures only noted: a start goes on without one).
    fn backup_saves(&self, reason: &str) {
        if let Err(e) = saves::backup(&self.data_folder(), &self.places.data.join("save-backups"), reason) {
            let _ = append(&self.places.logs().join("backup-errors.txt"), &format!("{e:#}\n"));
        }
    }

    /// Writes the picked preset's lines into the title's `settings.ini` (once the game folder
    /// names the title; until then they wait for the first start).
    fn apply_title_lines(&self) -> bool {
        let s = self.settings();
        let Some(ini) = self.title_ini() else { return false };
        let preset = presets::by_id(&s.preset);
        let mut lines = preset
            .map(|p| presets::title_lines(p, self.hw.nvidia, self.hw.vram_gb, self.hw.framegen, presets::mode(&s.pending_mode), s.pending_framegen, s.rr()))
            .unwrap_or_default();
        if let Some(p) = preset
            && title::set(&ini, "untested", &presets::untested_lines(p, self.hw.vram_gb)).is_err()
        {
            return false;
        }
        lines.push(("texture_detail", presets::texture_detail_for(&s.preset, s.safer, self.hw.vram_gb)));
        lines.push(("vram_limit", presets::vram_limit(&s.preset, self.hw.vram_gb)));
        if let Some(&(_, up)) = lines.iter().find(|&&(k, _)| k == "upscaler") {
            if up.eq_ignore_ascii_case("dlss-rr") {
                lines.push(("ray_reconstruction", "force on"));
            } else if up.eq_ignore_ascii_case("dlss") {
                lines.push(("ray_reconstruction", "off"));
            }
        }
        if lines.is_empty() || title::set(&ini, "picture", &lines).is_err() {
            return false;
        }
        let enables_fg = lines.iter().any(|(k, v)| {
            *k == "frame_generation" && !v.eq_ignore_ascii_case("off") && !v.eq_ignore_ascii_case("default")
        });
        if enables_fg && reflex2::on(&ini) {
            let _ = title::set(&ini, "layer", &[("frame_warp", "off")]);
        }
        let mut s = s;
        s.preset_pending = false;
        s.upscaler_moved = true;
        s.soft_shadows_moved = true;
        s.pending_mode.clear();
        s.pending_framegen = None;
        self.store(s).is_ok()
    }

    /// Once after an update from before 0.5.0: Ray Reconstruction for a preset that has it now
    /// (`presets::moved_upscaler`). Waits while the title's `settings.ini` is not known.
    fn move_upscaler(&self) {
        let mut s = self.settings();
        if s.upscaler_moved || s.preset_pending {
            return;
        }
        if let Some(p) = presets::by_id(&s.preset).filter(|_| s.rr().is_none()) {
            let Some(ini) = self.title_ini() else { return };
            let now = title::get(&ini, "upscaler");
            if let Some(new) = presets::moved_upscaler(p, self.hw.nvidia, self.hw.vram_gb, now.as_deref())
                && title::set(&ini, "picture", &[("upscaler", new)]).is_err()
            {
                return;
            }
        }
        s.upscaler_moved = true;
        let _ = self.store(s);
    }

    /// Once after an update from before 0.6.0: the soft shadows of a preset that wrote `low`
    /// (`presets::moved_soft_shadows`). Waits as [`App::move_upscaler`] does.
    fn move_soft_shadows(&self) {
        let mut s = self.settings();
        if s.soft_shadows_moved || s.preset_pending {
            return;
        }
        if let Some(p) = presets::by_id(&s.preset) {
            let Some(ini) = self.title_ini() else { return };
            let now = title::get(&ini, "shadow_soft_shadows");
            if let Some(new) = presets::moved_soft_shadows(p, self.hw.vram_gb, now.as_deref())
                && title::set(&ini, "untested", &[("shadow_soft_shadows", new)]).is_err()
            {
                return;
            }
        }
        s.soft_shadows_moved = true;
        let _ = self.store(s);
    }

    /// Text that may be shown or sent, without the player's name or folders.
    fn scrub(&self, text: &str) -> String {
        let user = std::env::var("USERNAME").ok();
        let computer = std::env::var("COMPUTERNAME").ok();
        let mut also = Vec::new();
        if let Some(dir) = self.game_dir() {
            also.push((dir.to_string_lossy().into_owned(), "<GAME>".to_string()));
        }
        also.push((self.places.here.to_string_lossy().into_owned(), "<VCRR>".to_string()));
        report::scrub(text, user.as_deref(), computer.as_deref(), &also)
    }

    fn log_path(&self, kind: &str) -> PathBuf {
        let logs = self.places.logs();
        let _ = std::fs::create_dir_all(&logs);
        // The five newest of each kind are kept.
        if let Ok(dir) = std::fs::read_dir(&logs) {
            let mut old: Vec<PathBuf> =
                dir.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(kind))).collect();
            old.sort();
            while old.len() >= 5 {
                let _ = std::fs::remove_file(old.remove(0));
            }
        }
        logs.join(format!("{kind}-{}.txt", now()))
    }

    fn last_adapter(&self) -> Option<String> {
        use std::io::Read;
        let mut head = Vec::new();
        std::fs::File::open(self.places.play_log()).ok()?.take(4 << 20).read_to_end(&mut head).ok()?;
        hw::adapter_in_log(&String::from_utf8_lossy(&head))
    }

    fn last_run(&self) -> Option<LastRun> {
        use std::io::{Read, Seek, SeekFrom};
        let mut file = std::fs::File::open(self.places.play_log()).ok()?;
        let len = file.metadata().ok()?.len();
        let mut head = Vec::new();
        let _ = std::io::Read::by_ref(&mut file).take(8 << 10).read_to_end(&mut head);
        let start = len.saturating_sub(256 << 10);
        file.seek(SeekFrom::Start(start)).ok()?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf).ok()?;
        parse_last_run_with_head(Some(&String::from_utf8_lossy(&head)), &String::from_utf8_lossy(&buf))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct LastRun {
    fps: f64,
    minutes: u32,
    vram_mb: Option<u32>,
    budget_mb: Option<u32>,
}

/// Parses a UTC timestamp prefix `YYYY-MM-DDTHH:MM:SS` into whole seconds since Unix epoch.
fn parse_iso_seconds(line: &str) -> Option<i64> {
    let b = line.trim_start().as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| std::str::from_utf8(&b[r]).ok()?.parse::<i64>().ok();
    let (y, m, d, hh, mm, ss) = (num(0..4)?, num(5..7)?, num(8..10)?, num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 59 {
        return None;
    }
    // Howard Hinnant civil-from-days inverse (exact Gregorian day count).
    let y_adj = y - i64::from(m <= 2);
    let era = y_adj.div_euclid(400);
    let yoe = y_adj.rem_euclid(400);
    let m_adj = m + if m > 2 { -3 } else { 9 };
    let doy = (153 * m_adj + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// Extracts the latest in-world FPS and VRAM usage from `play.log` (both Classic `session watch`
/// and Native `vcrr_pc::render::frames` lines).
#[cfg(test)]
fn parse_last_run(text: &str) -> Option<LastRun> {
    parse_last_run_with_head(None, text)
}

fn parse_last_run_with_head(head: Option<&str>, text: &str) -> Option<LastRun> {
    let text = errors::plain(text);
    let take_u32 = |haystack: &str, needle: &str| -> Option<u32> {
        let rest = haystack.split_once(needle)?.1;
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    };
    for line in text.lines().rev() {
        let Some((_, after_min)) = line.split_once("session watch: minute ") else { continue };
        let Some((min_str, rest)) = after_min.split_once(':') else { continue };
        let Ok(minutes) = min_str.trim().parse::<u32>() else { continue };
        let Some((_, after_world)) = rest.split_once("in the world ") else { continue };
        let Some((fps_str, _)) = after_world.split_once(" fps") else { continue };
        let Ok(fps) = fps_str.trim().parse::<f64>() else { continue };
        if !fps.is_finite() || fps <= 0.0 {
            continue;
        }
        let vram_mb = take_u32(rest, "the card's own in use ");
        let budget_mb = take_u32(rest, "its budget ");
        return Some(LastRun { fps, minutes, vram_mb, budget_mb });
    }
    // Native engine fallback: `vcrr_pc::render::frames: 35.8 fps, 27.9 ms a frame...; 6078 of 7188 MiB on the card`
    let mut samples = 0u32;
    let mut latest: Option<(f64, Option<u32>, Option<u32>)> = None;
    let mut render_secs: Option<u32> = None;
    for line in text.lines() {
        if let Some((_, after_frames)) = line.split_once("PC renderer: ")
            && let Some((_, after_comma)) = after_frames.split_once(" frames, ")
            && let Some((sec_str, _)) = after_comma.split_once(" s;")
            && let Ok(secs) = sec_str.trim().parse::<u32>()
        {
            render_secs = Some(secs);
        }
        let Some((_, rest)) = line.split_once("vcrr_pc::render::frames: ") else { continue };
        let Some((fps_str, after_fps)) = rest.split_once(" fps, ") else { continue };
        let Ok(fps) = fps_str.trim().parse::<f64>() else { continue };
        if !fps.is_finite() || fps <= 0.0 || fps > 150.0 {
            continue;
        }
        samples += 1;
        let (mut vram_mb, mut budget_mb) = (None, None);
        if let Some((_, mem)) = after_fps.split_once("; ")
            && let Some((used_s, tail)) = mem.split_once(" of ")
            && let Some((bud_s, _)) = tail.split_once(" MiB on the card")
        {
            vram_mb = used_s.trim().parse::<u32>().ok();
            budget_mb = bud_s.trim().parse::<u32>().ok();
        }
        latest = Some((fps, vram_mb, budget_mb));
    }
    let (fps, vram_mb, budget_mb) = latest?;
    // Prefer Native's exact cumulative session clock (`PC renderer: N frames, S s;`),
    // then fall back to full log ISO-8601 timestamp span (head -> tail), then sample count.
    let span_secs = || -> Option<u32> {
        let first_src = head.map(errors::plain);
        let start = first_src
            .as_deref()
            .unwrap_or(&text)
            .lines()
            .find_map(parse_iso_seconds)?;
        let end = text.lines().rev().find_map(parse_iso_seconds)?;
        u32::try_from(end.saturating_sub(start)).ok()
    };
    let minutes = render_secs
        .or_else(span_secs)
        .map_or_else(|| (samples * 5 / 60).max(1), |s| (s / 60).max(1));
    Some(LastRun { fps, minutes, vram_mb, budget_mb })
}

fn append(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::OpenOptions::new().create(true).append(true).open(path)?.write_all(text.as_bytes())
}

#[derive(Serialize)]
struct Init {
    settings: Settings,
    options: options::Options,
    option_problems: Vec<String>,
    hw: hw::Hardware,
    /// What the first setup fills in for this PC.
    recommended: presets::Pick,
    presets: &'static [presets::Preset],
    /// The presets that come with Ray Reconstruction on this card.
    rr_presets: Vec<&'static str>,
    /// The output sizes the first setup offers.
    sizes: Vec<&'static str>,
    resolutions: &'static [&'static str],
    vcrr_found: bool,
    native_available: bool,
    using_native: bool,
    source_tree: bool,
    release: String,
    updated: bool,
    prepared: prepared::State,
    libs: libs::Libs,
    package: String,
    cache_dir: String,
    /// What the title's `settings.ini` has for the upscaler now (F10 may have changed it).
    title: Option<serde_json::Value>,
    /// Performance summary from the last `play.log`, when available.
    last_run: Option<LastRun>,
}

/// The main display as it is now (a laptop is docked, a monitor swapped), and what goes with it.
#[derive(Serialize)]
struct Screen {
    display: Option<(u32, u32)>,
    recommended: presets::Pick,
    sizes: Vec<&'static str>,
}

#[tauri::command]
fn screen(app: State<'_, Arc<App>>) -> Screen {
    let display = hw::display();
    let recommended = presets::recommended_for_gpu(display, &app.hw);
    let mut sizes = presets::sizes(display, recommended.resolution);
    if app.hw.is_gtx() && !sizes.contains(&"1280x720") {
        sizes.insert(0, "1280x720");
    }
    Screen { display, sizes, recommended }
}

#[tauri::command]
fn init(app: State<'_, Arc<App>>) -> Init {
    let (options, option_problems) = app.options();
    let Screen { display, recommended, sizes } = screen(app.clone());
    Init {
        settings: app.settings(),
        options,
        option_problems,
        hw: hw::Hardware { display, ..app.hw.clone() },
        recommended,
        presets: &presets::PRESETS,
        rr_presets: presets::PRESETS.iter().filter(|p| presets::reconstructs(p, app.hw.nvidia, app.hw.vram_gb)).map(|p| p.id).collect(),
        sizes,
        resolutions: &options::RESOLUTIONS,
        vcrr_found: app.places.vcrr.is_some(),
        native_available: app.places.native_available(),
        using_native: app.use_native(),
        source_tree: app.places.source_tree.is_some(),
        release: update::current(),
        updated: app.updated.load(Ordering::Relaxed),
        prepared: app.prepared(),
        libs: app.libs(),
        package: app.scrub(&app.places.here.to_string_lossy()),
        cache_dir: app.cache_folder().to_string_lossy().into_owned(),
        title: app.title_ini().map(|ini| {
            let get = |k: &str| title::get(&ini, k).unwrap_or_else(|| "default".into());
            json!({
                "upscaler": get("upscaler"),
                "upscaler_mode": get("upscaler_mode"),
                "ray_reconstruction": get("ray_reconstruction"),
                "frame_generation": get("frame_generation"),
                "frame_generator": get("frame_generator"),
                "frame_rate": get("frame_rate"),
                "frame_warp": reflex2::on(&ini),
            })
        }),
        last_run: app.last_run(),
    }
}

#[tauri::command]
fn last_run(app: State<'_, Arc<App>>) -> Option<LastRun> {
    app.last_run()
}

/// The launcher's own choices (language, theme, display mode, intro video).
#[tauri::command]
fn save_settings(app: State<'_, Arc<App>>, settings: Settings) -> Res<Settings> {
    let mut s = app.settings();
    s.language = settings.language;
    s.theme = settings.theme;
    s.display_mode = if settings.display_mode == "windowed" { "windowed".into() } else { "borderless".into() };
    s.shader_compile = match settings.shader_compile.trim().to_ascii_lowercase().as_str() {
        "fast" => "fast".into(),
        "full" => "full".into(),
        _ => "medium".into(),
    };
    s.intro = settings.intro;
    s.hide_on_close = settings.hide_on_close;
    s.hdr = settings.hdr;
    s.owned_ids = settings.owned_ids.trim().to_string();
    s.heat_haze = settings.heat_haze;
    s.xess_fg = match settings.xess_fg.trim().to_ascii_lowercase().as_str() {
        "2" | "2x" => "2x".into(),
        "3" | "3x" => "3x".into(),
        "4" | "4x" => "4x".into(),
        _ => String::new(),
    };
    s.core_placement = match settings.core_placement.trim().to_ascii_lowercase().as_str() {
        "tiers" => "tiers".into(),
        "title" => "title".into(),
        "spread" => "spread".into(),
        "free" => "free".into(),
        _ => String::new(),
    };
    s.ds_speaker = settings.ds_speaker;
    s.rr_guides = settings.rr_guides;
    s.cache_dir = settings.cache_dir.trim().to_string();
    s.wizard_done = settings.wizard_done;
    app.store(s.clone())?;
    if let Some(ini) = app.title_ini() {
        let _ = fg::set_flat(&ini.with_file_name("menu_style.ini"), "hdr", if s.hdr { "1" } else { "0" });
    }
    Ok(s)
}

/// One line of `options.ini` (frame rate, output size, stream budget), checked as
/// `options.ps1` checks it.
#[tauri::command]
fn set_option(app: State<'_, Arc<App>>, key: String, value: String) -> Res<options::Options> {
    let value = value.trim().to_ascii_lowercase();
    let ok = match key.as_str() {
        "frame_rate" => value == "unlimited" || options::FRAME_RATES.contains(&value.as_str()),
        "resolution" => value == "default" || options::RESOLUTIONS.contains(&value.as_str()),
        "stream_budget" => options::valid_budget(&value),
        _ => false,
    };
    if !ok {
        return Err("bad-option".into());
    }
    if key == "frame_rate" {
        // The title's settings.ini, the line F10 shows and changes too (at once, no frame reset):
        // one place for it, and no variable that would fix it against the menu.
        let ini = app.title_ini().ok_or_else(|| "no-game".to_string())?;
        title::set(&ini, "picture", &[("frame_rate", value.as_str())]).map_err(err)?;
        return Ok(app.options().0);
    }
    options::set(&app.places.options_ini(), &key, &value).map_err(err)?;
    Ok(app.options().0)
}

#[tauri::command]
async fn pick_folder(app: AppHandle) -> Option<PathBuf> {
    let picked = app.dialog().file().blocking_pick_folder()?;
    picked.into_path().ok()
}

/// Checks a folder for the game; a folder with it becomes `game_dir` in `options.ini`.
#[tauri::command]
async fn check_game(app: State<'_, Arc<App>>, dir: Option<PathBuf>) -> Res<Option<game::GameCheck>> {
    let app = Arc::clone(&app);
    let Some(dir) = dir.or_else(|| app.game_dir()) else { return Ok(None) };
    let checked = tauri::async_runtime::spawn_blocking(move || game::check(&dir)).await.map_err(err)?;
    if checked.exe.is_some() {
        options::set(&app.places.options_ini(), "game_dir", &checked.dir.to_string_lossy()).map_err(err)?;
        if app.settings().preset_pending {
            app.apply_title_lines();
        }
    }
    *app.game.lock().unwrap() = Some(checked.clone());
    Ok(Some(checked))
}

/// Picks a preset (the console and the title's graphics lines) and, where given, the output size
/// (`options.ini`), the upscaler's mode, frame generation and Ray Reconstruction ("on", "off", or ""
/// for the preset's own). What is not given stays as it is.
#[tauri::command]
fn apply_preset(app: State<'_, Arc<App>>, id: String, resolution: Option<String>, mode: Option<String>, framegen: Option<bool>, rr: Option<String>) -> Res<Settings> {
    let p = presets::by_id(&id).ok_or("bad-preset")?;
    if rr.as_deref().is_some_and(|rr| !["on", "off", ""].contains(&rr)) {
        return Err("bad-option".into());
    }
    let mode = mode.map(|m| presets::mode(&m).ok_or("bad-option")).transpose()?;
    if let Some(r) = resolution {
        if !options::RESOLUTIONS.contains(&r.as_str()) {
            return Err("bad-option".into());
        }
        options::set(&app.places.options_ini(), "resolution", &r).map_err(err)?;
    }
    let mut s = app.settings();
    s.preset = p.id.into();
    s.console = p.console.into();
    s.safer = false;
    s.preset_pending = true;
    if let Some(m) = mode {
        s.pending_mode = m.into();
    }
    s.pending_framegen = framegen.or(s.pending_framegen);
    if let Some(rr) = rr {
        s.ray_reconstruction = rr;
    }
    app.store(s)?;
    app.apply_title_lines();
    Ok(app.settings())
}

/// The upscaler's mode alone, the preset's lines left as they are: into the title's
/// `settings.ini`, or with the pending preset where there is none yet.
#[tauri::command]
fn set_upscaler_mode(app: State<'_, Arc<App>>, mode: String) -> Res<Settings> {
    let mode = presets::mode(&mode).ok_or("bad-option")?;
    if let Some(ini) = app.title_ini() {
        title::set(&ini, "picture", &[("upscaler_mode", mode)]).map_err(err)?;
    } else {
        let mut s = app.settings();
        s.pending_mode = mode.into();
        app.store(s)?;
    }
    Ok(app.settings())
}

/// Ray Reconstruction on or off, for this preset and the ones picked after it: into the title's
/// `settings.ini`, or with the pending preset where there is none yet.
#[tauri::command]
fn set_ray_reconstruction(app: State<'_, Arc<App>>, on: bool) -> Res<Settings> {
    if !app.hw.nvidia {
        return Err("bad-option".into());
    }
    if let Some(ini) = app.title_ini() {
        let rr_val = if on { "force on" } else { "off" };
        title::set(&ini, "picture", &[("upscaler", presets::dlss(on)), ("ray_reconstruction", rr_val)]).map_err(err)?;
    }
    let mut s = app.settings();
    s.ray_reconstruction = if on { "on" } else { "off" }.into();
    app.store(s)?;
    Ok(app.settings())
}

#[tauri::command]
fn set_console(app: State<'_, Arc<App>>, console: String) -> Res<Settings> {
    if console != "series-s" && console != "series-x" {
        return Err("bad-console".into());
    }
    let mut s = app.settings();
    s.console = console;
    app.store(s)?;
    Ok(app.settings())
}

/// Crash Guard's safer settings, on or off.
#[tauri::command]
fn set_safer(app: State<'_, Arc<App>>, on: bool) -> Res<Settings> {
    let mut s = app.settings();
    s.safer = on;
    let detail = presets::texture_detail_for(&s.preset, on, app.hw.vram_gb);
    app.store(s)?;
    if let Some(ini) = app.title_ini() {
        title::set(&ini, "picture", &[("texture_detail", detail)]).map_err(err)?;
    }
    Ok(app.settings())
}

#[tauri::command]
fn libs_status(app: State<'_, Arc<App>>) -> libs::Libs {
    app.libs()
}

/// Downloads the missing libraries with `bin\libraries.ps1` (its pins and SHA-256 sums),
/// sending its lines as `libs` events.
#[tauri::command]
fn fetch_libs(handle: AppHandle, app: State<'_, Arc<App>>) -> Res<()> {
    let app = Arc::clone(&app);
    if !app.libs().can_fetch {
        return Err("no-libraries-ps1".into());
    }
    if app.fetching.swap(true, Ordering::SeqCst) {
        return Err("busy".into());
    }
    let command = libs::fetch_command(&app.places.bin);
    let args: Vec<String> = ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &command].map(String::from).to_vec();
    let started = run::spawn(Path::new("powershell.exe"), &args, &app.places.here, &[]);
    let (mut child, rx) = match started {
        Ok(c) => c,
        Err(e) => {
            app.fetching.store(false, Ordering::SeqCst);
            return Err(err(e));
        }
    };
    std::thread::spawn(move || {
        let mut log = String::new();
        for line in rx {
            let line = line.trim().to_string();
            if !line.is_empty() {
                let _ = handle.emit("libs", json!({ "state": "line", "line": app.scrub(&line) }));
                log.push_str(&line);
                log.push('\n');
            }
        }
        let _ = child.wait();
        let _ = std::fs::write(app.log_path("libraries"), &log);
        app.fetching.store(false, Ordering::SeqCst);
        let _ = handle.emit("libs", json!({ "state": "done", "libs": app.libs(), "details": app.scrub(report::tail(&log, 4000)) }));
    });
    Ok(())
}

#[tauri::command]
fn set_engine(app: State<'_, Arc<App>>, engine: String) -> Res<serde_json::Value> {
    let mut s = app.settings();
    s.engine = match engine.as_str() {
        "native" => "native".into(),
        "classic" => "classic".into(),
        _ => String::new(),
    };
    app.store(s.clone())?;
    Ok(json!({
        "settings": s,
        "using_native": app.use_native(),
        "prepared": app.prepared(),
    }))
}

#[tauri::command]
async fn heap_status(app: State<'_, Arc<App>>) -> Res<heap::Heap> {
    let app = Arc::clone(&app);
    tauri::async_runtime::spawn_blocking(move || app.heap()).await.map_err(err)
}

/// `vcrr nv-profile --mb 2048` (covering both `vcrr.exe` and `vcrr-game.exe`) as administrator.
#[tauri::command]
async fn heap_fix(app: State<'_, Arc<App>>) -> Res<serde_json::Value> {
    let app = Arc::clone(&app);
    let vcrr = app.places.vcrr.clone().ok_or("no-vcrr")?;
    let args = if app.places.native_available() {
        "nv-profile --mb 2048 --exe vcrr-game.exe"
    } else {
        "nv-profile --mb 2048"
    };
    tauri::async_runtime::spawn_blocking(move || {
        let outcome = heap::run_elevated(&vcrr, args, &app.places.here);
        json!({ "outcome": outcome, "heap": app.heap() })
    })
    .await
    .map_err(err)
}

#[tauri::command]
async fn checks(app: State<'_, Arc<App>>) -> Res<Vec<checks::Check>> {
    let app = Arc::clone(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let dir = app.game_dir();
        let cached = app.game.lock().unwrap().clone();
        let game = match (dir, cached) {
            (Some(dir), Some(c)) if c.dir == dir || c.dir.parent() == Some(dir.as_path()) => Some(c),
            (Some(dir), _) => {
                let c = game::check(&dir);
                *app.game.lock().unwrap() = Some(c.clone());
                Some(c)
            }
            _ => None,
        };
        let drive = game.as_ref().map(|g| hw::drive(&g.dir));
        let power = hw::power();
        let libs = app.libs();
        let heap = if app.hw.nvidia { app.heap() } else { heap::Heap::NotNvidia };
        let (_, problems) = app.options();
        let adapter = app.last_adapter();
        let xess_chosen = app.settings().xess_fg_arg().is_some()
            || app.title_ini().is_some_and(|ini| {
                title::get(&ini, "frame_generator").is_some_and(|v| v.eq_ignore_ascii_case("xess"))
                    || title::get(&ini, "upscaler").is_some_and(|v| v.eq_ignore_ascii_case("xess"))
            });
        checks::all(&checks::Seen {
            vcrr_found: app.places.vcrr.is_some(),
            game: game.as_ref(),
            libs: &libs,
            heap: &heap,
            hw: &app.hw,
            drive: drive.as_ref(),
            power: &power,
            last_adapter: adapter.as_deref(),
            options: &problems,
            xess_chosen,
        })
    })
    .await
    .map_err(err)
}

#[tauri::command]
fn open(app: State<'_, Arc<App>>, what: String) -> bool {
    let target = match what.as_str() {
        "driver" => "https://www.nvidia.com/en-us/drivers/".to_string(),
        "pagefile" => "SystemPropertiesPerformance.exe".to_string(),
        "powerplan" => "powercfg.cpl".to_string(),
        "graphics" => "ms-settings:display-advancedgraphics".to_string(),
        "powermode" => "ms-settings:powersleep".to_string(),
        "issues" => format!("https://github.com/{}/issues", update::REPO),
        "releases" => format!("https://github.com/{}/releases", update::REPO),
        "repo" => format!("https://github.com/{}", update::REPO),
        "support" => "https://ko-fi.com/sh4rron".to_string(),
        "logs" => {
            let _ = std::fs::create_dir_all(app.places.logs());
            app.places.logs().to_string_lossy().into_owned()
        }
        "saves" => {
            let dir = app.data_folder();
            let _ = std::fs::create_dir_all(&dir);
            dir.to_string_lossy().into_owned()
        }
        "game" => {
            let Some(dir) = app.game_dir() else { return false };
            dir.to_string_lossy().into_owned()
        }
        "package" => app.places.here.to_string_lossy().into_owned(),
        "cache" => {
            let dir = app.cache_folder();
            let _ = std::fs::create_dir_all(&dir);
            dir.to_string_lossy().into_owned()
        }
        "options" => app.places.options_ini().to_string_lossy().into_owned(),
        _ => return false,
    };
    run::open(&target)
}

/// Home's frame generation choices: the counts this card runs, the count and way picked.
#[tauri::command]
fn get_fg(app: State<'_, Arc<App>>) -> Option<serde_json::Value> {
    let ini = app.title_ini()?;
    let rtx_gen = hw::rtx_generation(&app.hw.gpu);
    let counts = fg::counts(app.hw.nvidia, rtx_gen);
    let dlss_fg = fg::uses_dlss(app.hw.nvidia, rtx_gen);
    let generator = fg::generator(app.hw.nvidia, rtx_gen);
    let ways = fg::ways(dlss_fg);
    let xess = title::get(&ini, "frame_generator").is_some_and(|g| g.eq_ignore_ascii_case(fg::XESS));
    let (counts, generator) = if xess { (&["off", "2x", "3x", "4x"][..], fg::XESS) } else { (counts, generator) };
    let count = title::get(&ini, "frame_generation").filter(|c| counts.contains(&c.as_str())).unwrap_or_else(|| "off".into());
    let backend = title::get(&ini.with_file_name("menu_style.ini"), "fg_backend")
        .filter(|b| fg::BACKENDS.contains(&b.as_str()))
        .unwrap_or_else(|| "streamline".into());
    let backend = if xess { fg::XESS.into() } else if dlss_fg { backend } else { "fsr".into() };
    Some(json!({
        "counts": counts,
        "count": count,
        "backends": ways,
        "backend": backend,
        "generator": generator,
    }))
}

/// Picks the frame count and the way frames are made, for the next Play.
#[tauri::command]
fn set_fg(app: State<'_, Arc<App>>, count: String, backend: String) -> Res<Option<serde_json::Value>> {
    let ini = app.title_ini().ok_or("no-game")?;
    let rtx_gen = hw::rtx_generation(&app.hw.gpu);
    let counts = fg::counts(app.hw.nvidia, rtx_gen);
    let dlss_fg = fg::uses_dlss(app.hw.nvidia, rtx_gen);
    let xess = backend == fg::XESS;
    let valid_counts = if xess { &["off", "2x", "3x", "4x"][..] } else { counts };
    if !valid_counts.contains(&count.as_str()) || !fg::ways(dlss_fg).contains(&backend.as_str()) {
        return Err("bad-option".into());
    }
    let generator = if xess { fg::XESS } else { fg::generator(app.hw.nvidia, rtx_gen) };
    let mut lines = vec![("frame_generation", count.as_str())];
    if count != "off" {
        lines.push(("frame_generator", generator));
    }
    title::set(&ini, "picture", &lines).map_err(err)?;
    let mut reflex2_disabled = false;
    if count != "off" && reflex2::on(&ini) {
        // Reflex 2 Frame Warp disables Streamline; turn it off whenever frame generation is enabled.
        title::set(&ini, "layer", &[("frame_warp", "off")]).map_err(err)?;
        reflex2_disabled = true;
    }
    if dlss_fg && !xess {
        fg::set_flat(&ini.with_file_name("menu_style.ini"), "fg_backend", &backend).map_err(err)?;
    }
    if fg::needs_unlocker(rtx_gen, &count) {
        fg::set_flat(&ini.with_file_name("menu_style.ini"), "mfg_unlocker", "1").map_err(err)?;
    }
    let mut out = get_fg(app);
    if let Some(serde_json::Value::Object(map)) = out.as_mut() {
        map.insert("reflex2_disabled".into(), json!(reflex2_disabled));
    }
    Ok(out)
}

/// Title (`settings.ini` `[picture]`) preferences exposed directly in Launcher Settings:
/// `(key, default, allowed_values)`.
const GAME_PREF_TITLE: &[(&str, &str, &[&str])] = &[
    ("upscaler", "default", &["default", "dlss", "dlss-rr", "fsr", "xess", "off"]),
    ("upscaler_mode", "default", &["default", "native", "ultra quality", "quality", "balanced", "performance", "ultra performance"]),
    ("rr_preset", "auto", &["auto", "d", "e", "f"]),
    ("upscaler_sharpening", "off", &["off", "0.2", "0.4", "0.6", "0.8", "1"]),
    ("reflex", "on", &["on", "boost", "off"]),
    ("texture_detail", "full", &["full", "1 level down", "2 levels down"]),
    ("vram_limit", "off", &["off", "90%", "85%", "80%", "75%", "70%"]),
    ("hdr_tonemap", "renodrt", &["renodrt", "renodx", "game", "aces", "dice", "reinhard", "off"]),
    ("vignette", "on", &["on", "off"]),
    ("film_grain", "on", &["on", "off"]),
    ("lens_flares", "on", &["on", "off"]),
    ("weather_fix", "on", &["on", "off"]),
    ("first_person", "off", &["off", "on"]),
];

/// Menu (`menu_style.ini`) preferences exposed directly in Launcher Settings:
/// `(key, default, allowed_values)`.
const GAME_PREF_MENU: &[(&str, &str, &[&str])] = &[
    ("depth_of_field", "on", &["on", "off"]),
    ("rt_ultra", "off", &["off", "auto", "crisp", "max"]),
    ("controls", "auto", &["auto", "mnk", "pad"]),
    ("prompts", "auto", &["auto", "xbox", "playstation", "keys"]),
    ("ds_triggers", "auto", &["auto", "1", "0"]),
    ("perf_overlay", "0", &["0", "mini", "1"]),
];

fn read_game_prefs(ini: &Path, bin: &Path, nvidia: bool) -> serde_json::Value {
    let menu = ini.with_file_name("menu_style.ini");
    let mut map = serde_json::Map::new();
    for &(key, def, allowed) in GAME_PREF_TITLE {
        let mut val = title::get(ini, key)
            .map(|v| v.trim().to_ascii_lowercase())
            .filter(|v| allowed.contains(&v.as_str()))
            .unwrap_or_else(|| def.to_string());
        if key == "upscaler"
            && val == "dlss"
            && title::get(ini, "ray_reconstruction")
                .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "on" | "force on"))
        {
            val = "dlss-rr".into();
        }
        map.insert(key.into(), json!(val));
    }
    for &(key, def, allowed) in GAME_PREF_MENU {
        let val = title::get(&menu, key)
            .map(|v| v.trim().to_ascii_lowercase())
            .filter(|v| allowed.contains(&v.as_str()))
            .unwrap_or_else(|| def.to_string());
        map.insert(key.into(), json!(val));
    }
    map.insert("dlss_rr_ready".into(), json!(nvidia && bin.join("dlss").join("nvngx_dlssd.dll").is_file()));
    map.insert("xess_ready".into(), json!(bin.join("xess").join("libxess.dll").is_file()));
    serde_json::Value::Object(map)
}

#[tauri::command]
fn get_game_prefs(app: State<'_, Arc<App>>) -> Option<serde_json::Value> {
    let ini = app.title_ini()?;
    Some(read_game_prefs(&ini, &app.places.bin, app.hw.nvidia))
}

#[tauri::command]
fn set_game_pref(app: State<'_, Arc<App>>, key: String, value: String) -> Res<Option<serde_json::Value>> {
    let ini = app.title_ini().ok_or("no-game")?;
    let val = value.trim().to_ascii_lowercase();
    if let Some(&(_, _, allowed)) = GAME_PREF_TITLE.iter().find(|(k, ..)| *k == key) {
        if !allowed.contains(&val.as_str()) {
            return Err("bad-option".into());
        }
        // Plain DLSS or Ray Reconstruction picked here is the same pick as on the home page.
        if key == "upscaler" && ["dlss", "dlss-rr"].contains(&val.as_str()) {
            let rr_val = if val == "dlss-rr" { "force on" } else { "off" };
            title::set(&ini, "picture", &[("upscaler", &val), ("ray_reconstruction", rr_val)]).map_err(err)?;
            let mut s = app.settings();
            s.ray_reconstruction = if val == "dlss-rr" { "on" } else { "off" }.into();
            app.store(s)?;
        } else {
            title::set(&ini, "picture", &[(&key, &val)]).map_err(err)?;
        }
        return Ok(Some(read_game_prefs(&ini, &app.places.bin, app.hw.nvidia)));
    }
    if let Some(&(_, _, allowed)) = GAME_PREF_MENU.iter().find(|(k, ..)| *k == key) {
        if !allowed.contains(&val.as_str()) {
            return Err("bad-option".into());
        }
        fg::set_flat(&ini.with_file_name("menu_style.ini"), &key, &val).map_err(err)?;
        return Ok(Some(read_game_prefs(&ini, &app.places.bin, app.hw.nvidia)));
    }
    Err("bad-option".into())
}

/// DLSS 5 neural rendering: whether its library is in place, whether it is on, and whether this card runs it.
#[tauri::command]
fn dlss5_status(app: State<'_, Arc<App>>) -> serde_json::Value {
    let runs = dlss5::runs_on(app.hw.nvidia, hw::rtx_generation(&app.hw.gpu));
    let installed = dlss5::installed(&app.places.bin);
    json!({ "nvidia": app.hw.nvidia, "rtx40": hw::rtx_generation(&app.hw.gpu) == Some(4), "runs": runs, "installed": installed, "on": app.settings().dlss5 && installed && runs })
}

/// The player picks their `nvngx_dlssnr.dll`: checked, copied into bin\dlss5 and turned on. None where cancelled.
#[tauri::command]
async fn dlss5_add(handle: AppHandle, app: State<'_, Arc<App>>) -> Res<Option<serde_json::Value>> {
    let Some(picked) = handle.dialog().file().add_filter(dlss5::DLL, &["dll"]).blocking_pick_file() else {
        return Ok(None);
    };
    dlss5::add(&app.places.bin, &picked.into_path().map_err(err)?, hw::rtx_generation(&app.hw.gpu))?;
    dlss5_set(app, true).map(Some)
}

/// Turns DLSS 5 on or off for the next Play (on only with the library in place).
#[tauri::command]
fn dlss5_set(app: State<'_, Arc<App>>, on: bool) -> Res<serde_json::Value> {
    if on && !dlss5::installed(&app.places.bin) {
        return Err("dlss5-missing".into());
    }
    let mut s = app.settings();
    s.dlss5 = on;
    app.store(s)?;
    Ok(dlss5_status(app))
}

/// Reflex 2 Frame Warp: whether its library is in place, whether it is on, and whether this card can run it.
#[tauri::command]
fn reflex2_status(app: State<'_, Arc<App>>) -> serde_json::Value {
    let on = app.title_ini().is_some_and(|ini| reflex2::on(&ini));
    json!({ "installed": reflex2::installed(&app.places.bin), "on": on, "nvidia": app.hw.nvidia })
}

/// The player picks the `nvngx_latewarp.dll` they downloaded: it is checked, copied into bin\reflex2 and the warp
/// turned on. None where the pick was cancelled.
#[tauri::command]
async fn reflex2_add(handle: AppHandle, app: State<'_, Arc<App>>) -> Res<Option<serde_json::Value>> {
    let Some(picked) = handle.dialog().file().add_filter("nvngx_latewarp.dll", &["dll"]).blocking_pick_file() else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(err)?;
    reflex2::add(&app.places.bin, &path)?;
    let ini = app.title_ini().ok_or("no-game")?;
    title::set(&ini, "layer", &[("frame_warp", "on")]).map_err(err)?;
    let mut fg_disabled = false;
    if fg_active(&ini) {
        title::set(&ini, "picture", &[("frame_generation", "off")]).map_err(err)?;
        fg_disabled = true;
    }
    let mut out = reflex2_status(app);
    if let serde_json::Value::Object(map) = &mut out {
        map.insert("fg_disabled".into(), json!(fg_disabled));
    }
    Ok(Some(out))
}

/// Download: fetches the archive that carries `nvngx_latewarp.dll`, keeps it only with the pinned SHA-256 and puts it
/// in bin\reflex2. Apply ([`reflex2_set`]) turns it on afterwards.
#[tauri::command]
async fn reflex2_download(app: State<'_, Arc<App>>) -> Res<serde_json::Value> {
    let app = Arc::clone(&app);
    let done = tauri::async_runtime::spawn_blocking({
        let app = Arc::clone(&app);
        move || -> Res<()> {
            let work = app.places.cache().join("reflex2-download");
            let command = reflex2::fetch_command(&work);
            let args: Vec<String> = ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &command].map(String::from).to_vec();
            let (mut child, rx) = run::spawn(Path::new("powershell.exe"), &args, &app.places.here, &[]).map_err(err)?;
            let mut log = String::new();
            for line in rx {
                log.push_str(line.trim());
                log.push('\n');
            }
            let _ = child.wait();
            let _ = std::fs::write(app.log_path("reflex2"), &log);
            if !log.contains("unpacked") {
                let _ = std::fs::remove_dir_all(&work);
                return Err("reflex2-download".into());
            }
            reflex2::take_fetched(&app.places.bin, &work).map_err(Into::into)
        }
    })
    .await
    .map_err(err)?;
    done?;
    Ok(json!({ "installed": reflex2::installed(&app.places.bin), "on": app.title_ini().is_some_and(|ini| reflex2::on(&ini)), "nvidia": app.hw.nvidia }))
}

/// Turns the warp on or off for the next Play (on only with the library in place).
#[tauri::command]
fn reflex2_set(app: State<'_, Arc<App>>, on: bool) -> Res<serde_json::Value> {
    if on && !reflex2::installed(&app.places.bin) {
        return Err("reflex2-missing".into());
    }
    let ini = app.title_ini().ok_or("no-game")?;
    title::set(&ini, "layer", &[("frame_warp", if on { "on" } else { "off" })]).map_err(err)?;
    let mut fg_disabled = false;
    if on && fg_active(&ini) {
        title::set(&ini, "picture", &[("frame_generation", "off")]).map_err(err)?;
        fg_disabled = true;
    }
    let mut out = reflex2_status(app);
    if let serde_json::Value::Object(map) = &mut out {
        map.insert("fg_disabled".into(), json!(fg_disabled));
    }
    Ok(out)
}

/// Whether `settings.ini` enables frame generation (`2x`..`6x`, anything other than `off`/`default`).
fn fg_active(ini: &Path) -> bool {
    title::get(ini, "frame_generation")
        .is_some_and(|v| !v.eq_ignore_ascii_case("off") && !v.eq_ignore_ascii_case("default"))
}

/// A web link a player posted, as one the browser may open: http(s) only, no spaces or control
/// characters, so a post can never start a program or open a local file.
fn web_link(url: &str) -> Option<&str> {
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    let ok = (lower.starts_with("https://") || lower.starts_with("http://"))
        && url.len() <= 2048
        && !url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"');
    ok.then_some(url)
}

/// Opens a link from the Community tab in the player's browser.
#[tauri::command]
fn open_link(url: String) -> bool {
    web_link(&url).is_some_and(run::open)
}

/// The newest game log for the Community tab's "send my log", without the player's name or
/// folders, at most its last 4 MB (the tab gzips it before it leaves).
#[tauri::command]
fn last_log(app: State<'_, Arc<App>>) -> Option<String> {
    let bytes = std::fs::read(app.places.play_log()).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    Some(app.scrub(report::tail(&text, 4_000_000)))
}

/// The command Play runs, for the Advanced page.
#[tauri::command]
fn play_command(app: State<'_, Arc<App>>) -> String {
    let exe = app.game_exe().unwrap_or_else(|| PathBuf::from("<game>"));
    let mut text = String::new();
    if app.use_native() {
        let dir = app.game_dir().unwrap_or_else(|| PathBuf::from("<game>"));
        for (k, v) in app.native_env(&dir) {
            text.push_str(&format!("set {k}={v}\n"));
        }
        text.push_str("bin\\vcrr-game.exe");
        if !app.settings().intro {
            text.push_str(" -skipToIIS");
        }
        return app.scrub(&text);
    }
    for (k, v) in app.env() {
        text.push_str(&format!("set {k}={v}\n"));
    }
    text.push_str("bin\\vcrr.exe");
    for a in app.run_args(&exe) {
        if a.contains(' ') {
            text.push_str(&format!(" \"{a}\""));
        } else {
            text.push(' ');
            text.push_str(&a);
        }
    }
    app.scrub(&text)
}

/// Writes each line to `log` as it comes (a crash keeps what was said) and collects the end.
fn pump_log(rx: std::sync::mpsc::Receiver<String>, log: &Path, mut each: impl FnMut(&str)) -> String {
    if let Some(dir) = log.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut file = std::fs::File::create(log).ok().map(std::io::BufWriter::new);
    let mut tail = String::new();
    for line in rx {
        if let Some(f) = file.as_mut() {
            let _ = writeln!(f, "{line}");
        }
        each(&line);
        tail.push_str(&line);
        tail.push('\n');
        if tail.len() > 400_000 {
            tail = report::tail(&tail, 200_000).to_string();
        }
    }
    if let Some(f) = file.as_mut() {
        let _ = f.flush();
    }
    tail
}

/// How long a preparation run that said it is done may take to leave before it is ended.
const PREPARE_EXIT_S: u64 = 45;

/// Whether a preparation run counts as finished: it said so, and it left cleanly or was ended
/// after saying so (its pipelines were written before the line).
fn prepare_counts(said_done: bool, clean_exit: bool, ended_after_done: bool) -> bool {
    said_done && (clean_exit || ended_after_done)
}

/// Graphics preparation: the pipeline preload run (`VCRR_PRELOAD=1`) with this start's
/// settings; it makes the pipelines, writes them and leaves before any input.
#[tauri::command]
fn prepare_start(handle: AppHandle, app: State<'_, Arc<App>>) -> Res<()> {
    let app = Arc::clone(&app);
    if app.prepare.lock().unwrap().is_some() || app.playing.load(Ordering::Relaxed) {
        return Err("busy".into());
    }
    if app.use_native() {
        return prepare_native_start(handle, app);
    }
    let vcrr = app.places.vcrr.clone().ok_or("no-vcrr")?;
    let exe = app.game_exe().ok_or("no-game")?;
    let mut env = app.env();
    env.push(("VCRR_PRELOAD".into(), "1".into()));
    let _ = std::fs::create_dir_all(app.cache_folder());
    let (mut child, rx) = run::spawn(&vcrr, &app.run_args(&exe), &app.places.here, &env).map_err(err)?;
    let job = Arc::new(run::Job::new_for(&child).ok_or("no-job")?);
    app.prepare_paused.store(false, Ordering::SeqCst);
    *app.prepare.lock().unwrap() = Some(Arc::clone(&job));
    let last = prepared::note(&app.places.data).map(|n| n.seconds);
    let log = app.places.here.join("logs").join("prepare.log");
    if let Some(hash) = &app.vcrr_hash {
        let _ = prepared::stopped(&app.places.data, hash);
    }
    std::thread::spawn(move || {
        let mut tracker = progress::Tracker::new(last);
        let _ = handle.emit("prepare", json!({ "state": "progress", "progress": tracker.progress() }));
        // A ticker: the estimate moves while the run is quiet.
        let ticking = Arc::new(AtomicBool::new(true));
        let shared = Arc::new(Mutex::new(tracker.progress()));
        {
            let (handle, ticking, shared) = (handle.clone(), Arc::clone(&ticking), Arc::clone(&shared));
            std::thread::spawn(move || {
                while ticking.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(1000));
                    if ticking.load(Ordering::Relaxed) {
                        let p = shared.lock().unwrap().clone();
                        let _ = handle.emit("prepare", json!({ "state": "progress", "progress": p, "tick": true }));
                    }
                }
            });
        }
        // Once the run says it is done, it has [`PREPARE_EXIT_S`] to leave; one that hangs on
        // its way out (a driver or overlay thread) is ended, and its work counts.
        let ended_after_done = Arc::new(AtomicBool::new(false));
        let mut watching = false;
        let tail = pump_log(rx, &log, |line| {
            if tracker.line(line) {
                let _ = handle.emit("prepare", json!({ "state": "progress", "progress": tracker.progress() }));
            }
            *shared.lock().unwrap() = tracker.progress();
            if tracker.done() && !watching {
                watching = true;
                let (job, ended) = (Arc::clone(&job), Arc::clone(&ended_after_done));
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(PREPARE_EXIT_S));
                    if Arc::strong_count(&job) > 1 {
                        ended.store(true, Ordering::SeqCst);
                        job.kill();
                    }
                });
            }
        });
        ticking.store(false, Ordering::Relaxed);
        let status = child.wait().ok();
        *app.prepare.lock().unwrap() = None;
        drop(job);
        let done = prepare_counts(tracker.done(), status.is_some_and(|s| s.success()), ended_after_done.load(Ordering::SeqCst));
        if done && let Some(hash) = &app.vcrr_hash {
            let cache = app.cache_folder();
            let _ = prepared::finished(&app.places.data, hash, app.translator.as_deref(), &app.hw.driver, &cache, tracker.elapsed_s());
        }
        let error = if done || app.prepare_paused.load(Ordering::SeqCst) { None } else { errors::classify(status.and_then(|s| s.code()), &tail) };
        let details = app.scrub(report::tail(&tail, 6000));
        let _ = std::fs::write(app.log_path("prepare"), app.scrub(&tail));
        let _ = handle.emit(
            "prepare",
            json!({ "state": if done { "done" } else { "stopped" }, "error": error, "details": details, "minutes": tracker.elapsed_s() / 60, "first": tracker.first(), "prepared": app.prepared() }),
        );
    });
    Ok(())
}

/// Native engine preparation: links `bin\vcrr-game.exe` via `vcrr-native.exe pc-program`
/// and compiles `<cache>\render.pack` via `vcrr-pack.exe` with live progress updates.
fn prepare_native_start(handle: AppHandle, app: Arc<App>) -> Res<()> {
    let native_cli = app.places.vcrr_native.clone().ok_or("no-vcrr")?;
    let pack_cli = app.places.vcrr_pack.clone().ok_or("no-vcrr")?;
    let exe = app.game_exe().ok_or("no-game")?;
    let game_dir = app.game_dir().ok_or("no-game")?;
    let cache = app.cache_folder();
    let _ = std::fs::create_dir_all(&cache);
    let vcrr_game = app.places.vcrr_game();
    let pack_out = cache.join("render.pack");
    let log = app.places.here.join("logs").join("prepare-native.log");
    app.prepare_paused.store(false, Ordering::SeqCst);
    if let Some(hash) = &app.vcrr_pack_hash {
        let _ = prepared::native_stopped(&app.places.data, hash);
    }
    let started = Instant::now();
    std::thread::spawn(move || {
        let emit_prog = |phase: &'static str, fraction: Option<f64>, pipelines: Option<u64>, left: Option<u64>| {
            let p = progress::Progress { phase, fraction, pipelines, left, elapsed_s: started.elapsed().as_secs() };
            let _ = handle.emit("prepare", json!({ "state": "progress", "progress": p }));
        };
        emit_prog("starting", Some(0.01), None, None);
        let mut full_log = String::new();
        // Step 1: link native game executable if missing or outdated.
        emit_prog("loading", Some(0.04), None, None);
        let link_args = vec![
            "pc-program".into(),
            exe.to_string_lossy().into_owned(),
            vcrr_game.to_string_lossy().into_owned(),
            update::current(),
        ];
        let link_ok = match run::spawn(&native_cli, &link_args, &app.places.bin, &[]) {
            Ok((mut child, rx)) => {
                if let Some(job) = run::Job::new_for(&child) {
                    *app.prepare.lock().unwrap() = Some(Arc::new(job));
                }
                for line in rx {
                    full_log.push_str(&line);
                    full_log.push('\n');
                }
                let ok = child.wait().is_ok_and(|s| s.success()) && vcrr_game.is_file();
                *app.prepare.lock().unwrap() = None;
                ok
            }
            Err(e) => {
                full_log.push_str(&format!("pc-program failed: {e}\n"));
                false
            }
        };
        if !link_ok {
            let _ = std::fs::write(&log, app.scrub(&full_log));
            let err_kind = if app.prepare_paused.load(Ordering::SeqCst) { None } else { Some("game") };
            let _ = handle.emit(
                "prepare",
                json!({ "state": "stopped", "error": err_kind, "details": app.scrub(report::tail(&full_log, 6000)), "minutes": started.elapsed().as_secs() / 60, "first": true, "prepared": app.prepared() }),
            );
            return;
        }
        // Step 2: build render.pack via vcrr-pack.exe with live "{done} of {all}" progress.
        emit_prog("building", Some(0.05), None, None);
        let mut pack_args = vec![
            game_dir.to_string_lossy().into_owned(),
            pack_out.to_string_lossy().into_owned(),
        ];
        if !app.hw.nvidia {
            if app.hw.gpu.to_ascii_lowercase().contains("amd") || app.hw.gpu.to_ascii_lowercase().contains("radeon") {
                pack_args.push("--amd".into());
            } else {
                pack_args.push("--other".into());
            }
        }
        if pack_out.is_file() && cache.join("render.pack.recipe").is_file() {
            pack_args.push("--before".into());
            pack_args.push(pack_out.to_string_lossy().into_owned());
        }
        let mut done = false;
        let mut exit_code = None;
        if let Ok((mut child, rx)) = run::spawn(&pack_cli, &pack_args, &app.places.bin, &[]) {
            if let Some(job) = run::Job::new_for(&child) {
                *app.prepare.lock().unwrap() = Some(Arc::new(job));
            }
            let tail = pump_log(rx, &log, |line| {
                // vcrr-pack prints: "<done> of <all>, <secs> s"
                if let Some((left_part, rest)) = line.trim().split_once(" of ")
                    && let Ok(d) = left_part.trim().parse::<u64>()
                    && let Some((all_part, _)) = rest.split_once(',')
                    && let Ok(all) = all_part.trim().parse::<u64>()
                    && all > 0
                {
                    let frac = 0.05 + 0.90 * (d as f64 / all as f64).min(1.0);
                    emit_prog("building", Some(frac), Some(all), Some(all.saturating_sub(d)));
                }
            });
            full_log.push_str(&tail);
            let status = child.wait().ok();
            exit_code = status.and_then(|s| s.code());
            *app.prepare.lock().unwrap() = None;
            done = status.is_some_and(|s| s.success()) && pack_out.metadata().is_ok_and(|m| m.len() > 16);
        }
        if done {
            emit_prog("done", Some(1.0), None, Some(0));
            if let Some(hash) = &app.vcrr_pack_hash {
                let _ = prepared::native_finished(&app.places.data, hash, &app.hw.driver, &cache, started.elapsed().as_secs());
            }
        }
        let error = if done || app.prepare_paused.load(Ordering::SeqCst) { None } else { errors::classify(exit_code, &full_log) };
        let details = app.scrub(report::tail(&full_log, 6000));
        let _ = std::fs::write(app.log_path("prepare"), app.scrub(&full_log));
        let _ = handle.emit(
            "prepare",
            json!({ "state": if done { "done" } else { "stopped" }, "error": error, "details": details, "minutes": started.elapsed().as_secs() / 60, "first": true, "prepared": app.prepared() }),
        );
    });
    Ok(())
}

/// WebView2's switches: Tauri's own (`--disable-features=...`) plus aggressive memory/CPU limits:
/// software drawing instead of a GPU process, one renderer capped at 96 MB V8 heap, 1 MB disk/media
/// caches, and no crashpad/telemetry/Edge background services.
const WEBVIEW_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,msEdgeCollections,msEdgeSidebar,msEdgeShopping,Translate,MediaRouter,OptimizationHints,InterestFeedContentSuggestions,AutofillServerCommunication \
    --disable-gpu --disable-gpu-compositing --renderer-process-limit=1 --no-first-run \
    --disable-background-networking --disable-component-update --disable-extensions \
    --disable-breakpad --disable-domain-reliability --disable-sync --disable-translate \
    --disable-speech-api --disable-default-apps --no-default-browser-check --metrics-recording-only \
    --disk-cache-size=1048576 --media-cache-size=1048576 --js-flags=--max-old-space-size=96";

/// Asks Windows to trim this launcher process's resident working set while waiting on the game.
#[cfg(windows)]
fn trim_working_set() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetProcessWorkingSetSize(process: isize, min: usize, max: usize) -> i32;
    }
    // SAFETY: -1 is the Win32 GetCurrentProcess() pseudo-handle; (MAX, MAX) trims the working set.
    unsafe {
        let _ = SetProcessWorkingSetSize(-1, usize::MAX, usize::MAX);
    }
}

#[cfg(not(windows))]
fn trim_working_set() {}

/// Makes the window again (after a game), or brings it forward.
fn show_window(handle: &AppHandle) {
    if let Some(w) = handle.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    // WebView2 keeps its profile in the package (launcher-data), not in the user's AppData.
    let data = handle.state::<Arc<App>>().places.data.join("webview");
    if let Some(config) = handle.config().app.windows.first()
        && let Ok(builder) = tauri::WebviewWindowBuilder::from_config(handle, config)
        && let Ok(win) = builder.data_directory(data).additional_browser_args(WEBVIEW_ARGS).build()
    {
        let h = handle.clone();
        win.on_window_event(move |event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app = h.state::<Arc<App>>();
                if !app.quitting.load(Ordering::SeqCst)
                    && !app.playing.load(Ordering::SeqCst)
                    && app.settings().hide_on_close
                {
                    api.prevent_close();
                    if let Some(w) = h.get_webview_window("main") {
                        let _ = w.hide();
                    }
                    trim_working_set();
                } else if !app.playing.load(Ordering::SeqCst)
                    && let Some(t) = app.tray.lock().unwrap().as_ref()
                {
                    t.remove();
                }
            }
        });
    }
}

/// How the last game ended, once: the window made after the game shows it.
#[tauri::command]
fn game_end(app: State<'_, Arc<App>>) -> Option<serde_json::Value> {
    app.game_end.lock().unwrap().take()
}

#[tauri::command]
fn prepare_stop(app: State<'_, Arc<App>>) {
    if let Some(job) = app.prepare.lock().unwrap().as_ref() {
        app.prepare_paused.store(true, Ordering::SeqCst);
        job.kill();
    }
}

#[tauri::command]
fn graphics_ready(app: State<'_, Arc<App>>) -> prepared::State {
    app.prepared()
}

/// Starts the game. Refused (with the reason, for the window to explain) while graphics are not
/// prepared, DLSS's files are missing on an NVIDIA card, or NVIDIA's shader heap is not set,
/// unless the player chose to go on anyway (`force` lists what to skip).
#[tauri::command]
async fn play(handle: AppHandle, app: State<'_, Arc<App>>, force: Option<Vec<String>>) -> Res<()> {
    let app = Arc::clone(&app);
    let force = force.unwrap_or_default();
    let skip = move |what: &str| force.iter().any(|f| f == what);
    let gate = Arc::clone(&app);
    let refusal = tauri::async_runtime::spawn_blocking(move || {
        if !skip("prepare") && !gate.prepared().ready() {
            return Some("not_prepared");
        }
        if !skip("libs") && gate.hw.nvidia && !gate.hw.is_gtx() && gate.libs().get("dlss").is_some_and(|s| !s.found()) {
            return Some("no-dlss");
        }
        if !skip("heap") && gate.hw.nvidia && gate.heap() == heap::Heap::Needed {
            return Some("heap");
        }
        if !skip("first-compile")
            && gate.use_native()
            && gate.settings().shader_compile_mode() == "fast"
            && gate.native_pipeline_cache_cold()
        {
            return Some("first-compile");
        }
        None
    })
    .await
    .map_err(err)?;
    if let Some(r) = refusal {
        return Err(r.into());
    }
    start_game(handle, app)
}

/// Starts `vcrr run`, the saves backed up first.
fn start_game(handle: AppHandle, app: Arc<App>) -> Res<()> {
    if app.prepare.lock().unwrap().is_some() || app.playing.swap(true, Ordering::SeqCst) {
        return Err("busy".into());
    }
    let started = (|| {
        let exe = app.game_exe().ok_or("no-game")?;
        let (_, problems) = app.options();
        if !problems.is_empty() {
            return Err("bad-options".to_string());
        }
        if app.settings().preset_pending {
            app.apply_title_lines();
        }
        app.move_upscaler();
        app.move_soft_shadows();
        app.backup_saves("play");
        for d in [app.cache_folder(), app.data_folder()] {
            let _ = std::fs::create_dir_all(d);
        }
        if app.use_native() {
            let vcrr_game = app.places.vcrr_game();
            if !vcrr_game.is_file() {
                let native_cli = app.places.vcrr_native.clone().ok_or("no-vcrr")?;
                let args = vec![
                    "pc-program".into(),
                    exe.to_string_lossy().into_owned(),
                    vcrr_game.to_string_lossy().into_owned(),
                    update::current(),
                ];
                let (mut link_child, link_rx) = run::spawn(&native_cli, &args, &app.places.bin, &[]).map_err(err)?;
                for _ in link_rx {}
                let ok = link_child.wait().is_ok_and(|s| s.success()) && vcrr_game.is_file();
                if !ok {
                    return Err("game".into());
                }
            }
            let game_dir = app.game_dir().ok_or("no-game")?;
            let env = app.native_env(&game_dir);
            let mut args = Vec::new();
            if !app.settings().intro {
                args.push("-skipToIIS".into());
            }
            return run::spawn(&vcrr_game, &args, &app.places.bin, &env).map_err(err);
        }
        let vcrr = app.places.vcrr.clone().ok_or("no-vcrr")?;
        run::spawn(&vcrr, &app.run_args(&exe), &app.places.here, &app.env()).map_err(err)
    })();
    let (mut child, rx) = match started {
        Ok(c) => c,
        Err(e) => {
            app.playing.store(false, Ordering::SeqCst);
            return Err(e);
        }
    };
    // The F10 menu shows its own stored console; the run takes the one passed here (`--console`).
    // Keep them the same so the menu does not show Series S on a Series X run.
    if let Some(ini) = app.title_ini() {
        let _ = fg::set_flat(&ini.with_file_name("menu_style.ini"), "console", app.settings().console_arg());
    }
    let began = Instant::now();
    let mut s = app.settings();
    s.vcrr_hash = app.vcrr_hash.clone();
    let _ = app.store(s);
    *app.game_end.lock().unwrap() = None;
    // While the game runs only this process waits on it: the window and its WebView2 processes
    // go away, and come back when the game ends.
    if let Some(w) = handle.get_webview_window("main") {
        let _ = w.destroy();
    }
    trim_working_set();

    std::thread::spawn(move || {
        let log = app.places.play_log();
        let tail = pump_log(rx, &log, |_| {});
        let code = child.wait().ok().and_then(|s| s.code());
        let mut error = errors::classify(code, &tail);
        // A lost device with the shader heap at the driver's default is the heap.
        if error == Some("gpu") && app.hw.nvidia && app.heap() == heap::Heap::Needed {
            error = Some("heap");
        }
        let details = app.scrub(&format!(
            "exit code {}, after {} min\n{}",
            code.map_or("none".into(), |c| c.to_string()),
            began.elapsed().as_secs() / 60,
            report::tail(&tail, 5000),
        ));
        app.playing.store(false, Ordering::SeqCst);
        let safer = app.settings().safer;
        *app.game_end.lock().unwrap() = Some(
            json!({ "state": "ended", "error": error, "details": details, "minutes": began.elapsed().as_secs() / 60, "safer": safer }),
        );
        show_window(&handle);
    });
    Ok(())
}

/// Native Windows notification for Community replies and @mentions (skipped while playing or
/// while the player is already looking at that room in a focused window).
#[tauri::command]
fn notify_chat(
    handle: AppHandle,
    app: State<'_, Arc<App>>,
    title: String,
    body: String,
    room: String,
    active_room: bool,
) {
    if app.playing.load(Ordering::SeqCst) {
        return;
    }
    if active_room
        && handle.get_webview_window("main").is_some_and(|w| {
            w.is_visible().unwrap_or(false)
                && w.is_focused().unwrap_or(false)
                && !w.is_minimized().unwrap_or(false)
        })
    {
        return;
    }
    if let Some(t) = app.tray.lock().unwrap().as_ref() {
        t.notify(&title, &body, Some(room));
    }
}

/// The Community page's sign-in, for presence while the game runs (none when signed out).
#[tauri::command]
fn presence_config(app: State<'_, Arc<App>>, server: String, token: Option<String>, spotify: bool) {
    *app.presence.lock().unwrap() = token.filter(|t| !t.is_empty() && server.starts_with("https://")).map(|token| presence::Config { server, token, spotify });
}

/// What Spotify plays now and where it is in it, for the Community page.
#[tauri::command]
async fn spotify_now() -> Option<presence::Playing> {
    tauri::async_runtime::spawn_blocking(presence::spotify_playing).await.ok().flatten()
}

/// Crash Guard's "Play again with safer settings".
#[tauri::command]
fn play_safer(handle: AppHandle, app: State<'_, Arc<App>>) -> Res<Settings> {
    let app = Arc::clone(&app);
    let mut s = app.settings();
    s.safer = true;
    app.store(s)?;
    if let Some(ini) = app.title_ini() {
        let _ = title::set(&ini, "picture", &[("texture_detail", presets::SAFER_TEXTURES)]);
    }
    start_game(handle, Arc::clone(&app))?;
    Ok(app.settings())
}

/// Save backups: the list, one now, and putting one back (only while the game is closed).
#[tauri::command]
fn backups(app: State<'_, Arc<App>>) -> Vec<saves::Backup> {
    saves::list(&app.places.data.join("save-backups"))
}

#[tauri::command]
fn backup_now(app: State<'_, Arc<App>>) -> Res<Option<saves::Backup>> {
    saves::backup(&app.data_folder(), &app.places.data.join("save-backups"), "manual").map_err(err)
}

#[tauri::command]
fn restore_backup(app: State<'_, Arc<App>>, id: String) -> Res<()> {
    if app.playing.load(Ordering::SeqCst) {
        return Err("busy".into());
    }
    saves::restore(&app.data_folder(), &app.places.data.join("save-backups"), &id).map_err(err)
}

/// Saves of other builds: those in the folders beside this one, those in a folder the player
/// picked, and taking one set in (only while the game is closed; ours are backed up first).
#[tauri::command]
fn import_beside(app: State<'_, Arc<App>>) -> Vec<saves::Found> {
    saves::beside(&app.places.here, &app.data_folder())
}

#[tauri::command]
fn import_scan(app: State<'_, Arc<App>>, dir: PathBuf) -> Vec<saves::Found> {
    saves::find(&dir, &app.data_folder())
}

#[tauri::command]
fn import_saves(app: State<'_, Arc<App>>, dir: PathBuf) -> Res<()> {
    if app.playing.load(Ordering::SeqCst) {
        return Err("busy".into());
    }
    saves::import(&app.data_folder(), &app.places.data.join("save-backups"), &dir).map_err(err)
}

/// Deletes the translated shaders and pipelines (`cache\shaders`, `cache\pipelines`); the next
/// preparation makes them again.
#[tauri::command]
fn clear_cache(app: State<'_, Arc<App>>) -> Res<()> {
    if app.playing.load(Ordering::SeqCst) || app.prepare.lock().unwrap().is_some() {
        return Err("busy".into());
    }
    let cache = app.cache_folder();
    for f in ["shaders", "pipelines"] {
        let dir = cache.join(f);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(err)?;
        }
    }
    for f in ["render.pack", "render.pack.recipe", "render.pack.missing.txt"] {
        let p = cache.join(f);
        if p.exists() {
            let _ = std::fs::remove_file(&p);
        }
    }
    for f in ["prepared.json", "prepare-partial.json", "native-prepared.json", "native-prepare-partial.json"] {
        let _ = std::fs::remove_file(app.places.data.join(f));
    }
    Ok(())
}

#[derive(Serialize)]
struct UpdateInfo {
    current: String,
    /// A newer release, when there is one.
    release: Option<update::Release>,
    /// How many releases are newer than this one (at least 1 when `release` is there).
    behind: u32,
    /// Updates are installed from here (not a build out of the repository).
    can_install: bool,
    rollbacks: Vec<String>,
}

#[tauri::command]
async fn check_update(app: State<'_, Arc<App>>) -> Res<UpdateInfo> {
    let app = Arc::clone(&app);
    let latest = tauri::async_runtime::spawn_blocking(update::latest).await.map_err(err)?;
    let latest = latest.map_err(|e| app.scrub(&e.to_string()))?;
    let release = Some(latest).filter(|r| update::newer(&r.tag, &update::current()));
    let behind = if release.is_some() {
        let counted = tauri::async_runtime::spawn_blocking(|| update::behind(&update::current())).await.ok().and_then(Result::ok);
        counted.unwrap_or(0).max(1)
    } else {
        0
    };
    Ok(UpdateInfo {
        current: update::current(),
        release,
        behind,
        can_install: app.places.source_tree.is_none() && app.places.vcrr.is_some(),
        rollbacks: update::rollbacks(&app.places.data),
    })
}

#[tauri::command]
async fn install_update(handle: AppHandle, app: State<'_, Arc<App>>, release: update::Release) -> Res<()> {
    let app = Arc::clone(&app);
    if app.places.source_tree.is_some() {
        return Err("source-tree".into());
    }
    if app.playing.load(Ordering::SeqCst) {
        return Err("busy".into());
    }
    if app.updating.swap(true, Ordering::SeqCst) {
        return Err("updating".into());
    }
    struct ClearUpdating(Arc<App>);
    impl Drop for ClearUpdating {
        fn drop(&mut self) {
            self.0.updating.store(false, Ordering::SeqCst);
        }
    }
    let _guard = ClearUpdating(Arc::clone(&app));
    app.backup_saves("update");
    let (here, data) = (app.places.here.clone(), app.places.data.clone());
    let emit_h = handle.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        update::install_with_progress(&release, &here, &data, |p| {
            let _ = emit_h.emit("update-progress", p);
        })
    })
    .await
    .map_err(err)?
    .map_err(|e| app.scrub(&format!("{e:#}")));
    res?;
    restart(&handle);
    Ok(())
}

#[tauri::command]
async fn rollback(handle: AppHandle, app: State<'_, Arc<App>>, tag: String) -> Res<()> {
    let app = Arc::clone(&app);
    let (here, data) = (app.places.here.clone(), app.places.data.clone());
    tauri::async_runtime::spawn_blocking(move || update::rollback(&tag, &here, &data))
        .await
        .map_err(err)?
        .map_err(|e| app.scrub(&format!("{e:#}")))?;
    restart(&handle);
    Ok(())
}

fn restart(handle: &AppHandle) {
    let app = handle.state::<Arc<App>>();
    app.quitting.store(true, Ordering::SeqCst);
    if let Some(t) = app.tray.lock().unwrap().as_ref() {
        t.remove();
    }
    if let Ok(me) = std::env::current_exe() {
        let _ = std::process::Command::new(me).args(std::env::args_os().skip(1)).spawn();
    }
    handle.exit(0);
}

/// The bug report .zip, saved where the player says (the Desktop by default), shown in Explorer.
#[tauri::command]
async fn bug_report(handle: AppHandle, app: State<'_, Arc<App>>, note: String) -> Res<Option<PathBuf>> {
    let app = Arc::clone(&app);
    let mut dialog = handle.dialog().file().set_file_name(format!("vcrr-report-{}.zip", now())).add_filter("Zip", &["zip"]);
    if let Some(desktop) = std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Desktop")) {
        dialog = dialog.set_directory(desktop);
    }
    let Some(target) = dialog.blocking_save_file().and_then(|p| p.into_path().ok()) else { return Ok(None) };
    let zip = tauri::async_runtime::spawn_blocking(move || -> anyhow::Result<PathBuf> {
        let mut files: Vec<(String, String)> = Vec::new();
        let (o, problems) = app.options();
        let summary = json!({
            "launcher": update::current(),
            "hardware": app.hw,
            "settings": app.settings(),
            "options": o,
            "option_problems": problems,
            "command": play_command_text(&app),
            "game": app.game.lock().unwrap().as_ref().map(|g| json!({ "status": g.status, "build": g.build, "problems": g.problems })),
            "libraries": app.libs(),
            "shader_heap": app.heap(),
            "prepared": app.prepared(),
            "note": note,
        });
        files.push(("summary.json".into(), app.scrub(&serde_json::to_string_pretty(&summary)?)));
        let mut add = |path: &Path, name: String| {
            if let Ok(bytes) = std::fs::read(path) {
                let text = String::from_utf8_lossy(&bytes);
                files.push((name, app.scrub(report::tail(&text, 4_000_000))));
            }
        };
        add(&app.places.play_log(), "play.log".into());
        add(&app.places.here.join("logs").join("prepare.log"), "prepare.log".into());
        add(&app.places.here.join("logs").join("prepare-native.log"), "prepare-native.log".into());
        add(&app.places.options_ini(), "options.ini".into());
        if let Ok(dir) = std::fs::read_dir(app.data_folder()) {
            for title in dir.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.is_dir()) {
                let id = title.file_name().unwrap_or_default().to_string_lossy().into_owned();
                add(&title.join("settings.ini"), format!("{id}-settings.ini"));
                add(&title.join("menu_style.ini"), format!("{id}-menu_style.ini"));
                add(&title.join("crashes.log"), format!("{id}-crashes.log"));
            }
        }
        if let Ok(dir) = std::fs::read_dir(app.places.logs()) {
            let mut ours: Vec<PathBuf> = dir.filter_map(|e| Some(e.ok()?.path())).collect();
            ours.sort();
            for log in ours.iter().rev().take(4) {
                add(log, format!("launcher-{}", log.file_name().unwrap_or_default().to_string_lossy()));
            }
        }
        report::pack(&files, &app.places.data.join("report-staging"), &target)
    })
    .await
    .map_err(err)?
    .map_err(err)?;
    run::reveal(&zip);
    Ok(Some(zip))
}

fn play_command_text(app: &App) -> String {
    if app.use_native() {
        let mut cmd = "vcrr-game.exe".to_string();
        if !app.settings().intro {
            cmd.push_str(" -skipToIIS");
        }
        return format!("{cmd}  (VCRR Native, {})", app.settings().console_arg());
    }
    let exe = app.game_exe().unwrap_or_else(|| PathBuf::from("<game>"));
    format!("vcrr.exe {}", app.run_args(&exe).join(" "))
}

fn main() {
    #[cfg(windows)]
    dll_search::restrict();
    let places = Places::find();
    let mut settings = Settings::load(&places.data);
    let hw = hw::detect();
    let vcrr_hash = places.vcrr.as_deref().and_then(|v| game::hash_file(v).ok());
    let vcrr_pack_hash = places.vcrr_pack.as_deref().and_then(|v| game::hash_file(v).ok());
    let translator = places.vcrr.as_deref().and_then(run::translator_id);
    let updated = matches!((&settings.vcrr_hash, &vcrr_hash), (Some(old), Some(new)) if old != new);
    if (settings.vcrr_hash.is_none() || updated) && vcrr_hash.is_some() {
        settings.vcrr_hash = vcrr_hash.clone();
        let _ = settings.save(&places.data);
    }
    let app = Arc::new(App {
        places,
        settings: Mutex::new(settings),
        hw,
        game: Mutex::new(None),
        vcrr_hash,
        vcrr_pack_hash,
        translator,
        updated: AtomicBool::new(updated),
        prepare: Mutex::new(None),
        prepare_paused: AtomicBool::new(false),
        fetching: AtomicBool::new(false),
        updating: AtomicBool::new(false),
        playing: AtomicBool::new(false),
        quitting: AtomicBool::new(false),
        tray: Mutex::new(None),
        presence: Mutex::new(None),
        game_end: Mutex::new(None),
    });
    app.move_upscaler();
    app.move_soft_shadows();
    {
        // Community presence (in game, Spotify): a sleeping thread until the page signs in.
        let app = Arc::clone(&app);
        std::thread::Builder::new()
            .name("presence".into())
            .spawn(move || presence::run(|| app.presence.lock().unwrap().clone(), || app.playing.load(Ordering::SeqCst)))
            .ok();
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app)
        .setup(|app| {
            let handle = app.handle().clone();
            let open_h = handle.clone();
            let quit_h = handle.clone();
            let icon = tray::Tray::start(
                move |room| {
                    let state = open_h.state::<Arc<App>>();
                    if state.playing.load(Ordering::SeqCst) {
                        return;
                    }
                    show_window(&open_h);
                    if let Some(room) = room {
                        let _ = open_h.emit("community-open", json!({ "room": room }));
                    }
                },
                move || {
                    let state = quit_h.state::<Arc<App>>();
                    state.quitting.store(true, Ordering::SeqCst);
                    quit_h.exit(0);
                },
            );
            *handle.state::<Arc<App>>().tray.lock().unwrap() = icon;
            show_window(&handle);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            init,
            screen,
            last_run,
            dlss5_status,
            dlss5_add,
            dlss5_set,
            reflex2_status,
            reflex2_add,
            reflex2_download,
            reflex2_set,
            save_settings,
            set_option,
            pick_folder,
            check_game,
            apply_preset,
            set_upscaler_mode,
            set_ray_reconstruction,
            set_console,
            set_engine,
            set_safer,
            libs_status,
            fetch_libs,
            heap_status,
            heap_fix,
            open_link,
            last_log,
            get_fg,
            set_fg,
            get_game_prefs,
            set_game_pref,
            presence_config,
            notify_chat,
            spotify_now,
            checks,
            open,
            play_command,
            prepare_start,
            prepare_stop,
            graphics_ready,
            play,
            play_safer,
            backups,
            backup_now,
            restore_backup,
            import_beside,
            import_scan,
            import_saves,
            clear_cache,
            check_update,
            install_update,
            rollback,
            bug_report,
            game_end,
        ])
        .build(tauri::generate_context!())
        .expect("the launcher could not start")
        .run(|handle, event| {
            // The window closes while the game runs; the launcher stays to wait on the game.
            match event {
                tauri::RunEvent::ExitRequested { code: None, api, .. } => {
                    if handle.state::<Arc<App>>().playing.load(Ordering::SeqCst) {
                        api.prevent_exit();
                    }
                }
                tauri::RunEvent::Exit => {
                    if let Some(t) = handle.state::<Arc<App>>().tray.lock().unwrap().as_ref() {
                        t.remove();
                    }
                }
                _ => {}
            }
        });
}

#[cfg(test)]
mod prepare_tests {
    use super::prepare_counts;

    /// A run that said it is done and was then ended for hanging on its way out counts as
    /// prepared (it held the launcher at 100% before); a run that never said so never does.
    #[test]
    fn a_done_run_ended_while_leaving_counts() {
        assert!(prepare_counts(true, true, false));
        assert!(prepare_counts(true, false, true));
        assert!(!prepare_counts(true, false, false));
        assert!(!prepare_counts(false, true, false));
        assert!(!prepare_counts(false, false, true));
    }
}

#[cfg(test)]
mod link_tests {
    use super::web_link;

    #[test]
    fn only_web_links_open() {
        assert!(web_link("https://youtu.be/abc").is_some());
        assert!(web_link("HTTP://medal.tv/clip").is_some());
        for bad in ["file:///C:/Windows/system32/calc.exe", "calc.exe", "ms-settings:display", "https://a.b/ x", "https://a\"b", "javascript:alert(1)", ""] {
            assert!(web_link(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn fg_active_detects_only_enabled_multipliers() {
        let dir = tempfile::tempdir().unwrap();
        let ini = dir.path().join("settings.ini");
        std::fs::write(&ini, "[picture]\nframe_generation = off\n").unwrap();
        assert!(!super::fg_active(&ini));
        std::fs::write(&ini, "[picture]\nframe_generation = default\n").unwrap();
        assert!(!super::fg_active(&ini));
        for on in ["2x", "3x", "4x", "6x"] {
            std::fs::write(&ini, format!("[picture]\nframe_generation = {on}\n")).unwrap();
            assert!(super::fg_active(&ini), "{on}");
        }
    }

    #[test]
    fn parse_last_run_reads_latest_session_watch() {
        let log = "\
2026-12-19T08:50:55Z INFO session watch: minute 1: in the world 22.2 fps with 0.0 ms a frame; the card's own in use 6339, its budget 6958
2026-12-19T08:55:58Z INFO session watch: minute 6: in the world 25.7 fps with 0.0 ms a frame (best: 28.8 fps); the card's own in use 6263 (-137), its budget 6949 (-112)
";
        let got = super::parse_last_run(log).unwrap();
        assert_eq!(got.minutes, 6);
        assert!((got.fps - 25.7).abs() < 0.01);
        assert_eq!(got.vram_mb, Some(6263));
        assert_eq!(got.budget_mb, Some(6949));
        assert!(super::parse_last_run("no session watch lines here").is_none());
        let native_log = "\
2026-12-29T16:00:00Z  INFO vcrr_pc::render::frames: 35.8 fps, 27.9 ms a frame (middle 27.4 ms, 99% under 33.1 ms); 6078 of 7188 MiB on the card
2026-12-29T16:11:00Z  INFO vcrr_pc::render::hooks: PC renderer: 29728 frames, 660 s; 12 contexts, 0 panics
";
        let ngot = super::parse_last_run(native_log).unwrap();
        assert!((ngot.fps - 35.8).abs() < 0.01);
        assert_eq!(ngot.minutes, 11);
        assert_eq!(ngot.vram_mb, Some(6078));
        assert_eq!(ngot.budget_mb, Some(7188));
        // Head + tail timestamp span fallback when renderer counter is absent from tail
        let head = "2026-12-30T23:30:00.123456Z  INFO vcrr_pc::start: this version: v0.7.5\n";
        let tail = "2026-12-31T00:17:30.000000Z  INFO vcrr_pc::render::frames: 41.2 fps, 24.2 ms a frame; 5900 of 7188 MiB on the card\n";
        let span = super::parse_last_run_with_head(Some(head), tail).unwrap();
        assert_eq!(span.minutes, 47);
    }

    #[test]
    fn game_pref_keys_and_values_match_title_settings() {
        for &(key, def, allowed) in super::GAME_PREF_TITLE {
            assert!(allowed.contains(&def), "{key} default {def} not in allowed");
            let s = vcrr_game::settings::SETTINGS
                .iter()
                .find(|s| s.key == key)
                .unwrap_or_else(|| panic!("{key} is not a vcrr_game setting"));
            for &val in allowed {
                if val == "default" {
                    continue;
                }
                assert!(
                    s.choices.iter().any(|c| c.text.eq_ignore_ascii_case(val)),
                    "{key} = {val} not in {:?}",
                    s.choices.iter().map(|c| c.text).collect::<Vec<_>>()
                );
            }
        }
        let d = tempfile::tempdir().unwrap();
        let ini = d.path().join("settings.ini");
        crate::title::set(&ini, "picture", &[("upscaler", "dlss-rr"), ("vignette", "off"), ("weather_fix", "off")]).unwrap();
        crate::fg::set_flat(&ini.with_file_name("menu_style.ini"), "depth_of_field", "off").unwrap();
        crate::fg::set_flat(&ini.with_file_name("menu_style.ini"), "rt_ultra", "crisp").unwrap();
        let prefs = super::read_game_prefs(&ini, d.path(), true);
        assert_eq!(prefs["upscaler"], "dlss-rr");
        assert_eq!(prefs["vignette"], "off");
        assert_eq!(prefs["weather_fix"], "off");
        assert_eq!(prefs["depth_of_field"], "off");
        assert_eq!(prefs["rt_ultra"], "crisp");
        assert_eq!(prefs["film_grain"], "on");
    }
}

#[cfg(test)]
mod i18n_tests {
    use std::collections::BTreeSet;

    /// The keys of one `ui/i18n/*.js` file: each single-quoted string (escapes skipped) followed
    /// by a colon.
    fn keys(text: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '/' && chars.peek() == Some(&'/') {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
                continue;
            }
            if c != '\'' {
                continue;
            }
            let mut s = String::new();
            while let Some(c) = chars.next() {
                match c {
                    '\\' => {
                        if let Some(n) = chars.next() {
                            s.push(n);
                        }
                    }
                    '\'' => break,
                    _ => s.push(c),
                }
            }
            while chars.peek().is_some_and(|c| *c == ' ') {
                chars.next();
            }
            if chars.peek() == Some(&':') {
                out.insert(s);
            }
        }
        out
    }

    /// A key written twice in one file: the later text silently replaces the first.
    #[test]
    fn no_text_is_written_twice() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/i18n");
        for file in std::fs::read_dir(dir).unwrap().flatten() {
            let text = std::fs::read_to_string(file.path()).unwrap();
            let mut seen = BTreeSet::new();
            for line in text.lines() {
                let Some((key, _)) = line.trim_start().strip_prefix('\'').and_then(|l| l.split_once("':")) else { continue };
                assert!(seen.insert(key), "{:?}: {key} is there twice", file.file_name());
            }
            assert!(seen.len() > 100, "{:?}: only {} read", file.file_name(), seen.len());
        }
    }

    /// Every language has only keys English has, and every one is loaded by the window.
    #[test]
    fn languages_match_english() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let html = std::fs::read_to_string(dir.join("index.html")).unwrap();
        let en = keys(&std::fs::read_to_string(dir.join("i18n/en.js")).unwrap());
        assert!(en.len() > 300, "{}", en.len());
        let mut n = 0;
        for entry in std::fs::read_dir(dir.join("i18n")).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            assert!(html.contains(&format!("i18n/{name}")), "{name} is not loaded by index.html");
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(!text.contains('\u{2014}'), "{name} has an em dash");
            let lang = keys(&text);
            let extra: Vec<_> = lang.difference(&en).collect();
            assert!(extra.is_empty(), "{name}: keys English lacks: {extra:?}");
            let missing: Vec<_> = en.difference(&lang).collect();
            assert!(missing.is_empty(), "{name}: missing {missing:?}");
            n += 1;
        }
        assert!(n >= 9, "{n} languages");
    }
}
