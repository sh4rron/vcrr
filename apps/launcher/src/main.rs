//! VCRR's launcher: a first-run setup (game folder, the libraries beside vcrr.exe, NVIDIA's
//! shader heap, the settings for this PC, graphics preparation), then one Play button.
//!
//! It starts `vcrr.exe` exactly as `package/bin/launch.ps1` does (`series-s.cmd` and
//! `series-x.cmd`, which keep working beside it): `vcrr run <game> --execute`, from the package
//! folder, with the switches `launch.ps1` sets from `options.ini`. The window is plain
//! HTML/CSS/JS in `ui/`; this side does the work and sends progress as events.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod checks;
mod errors;
mod game;
mod heap;
mod hw;
mod libs;
mod options;
mod places;
mod prepared;
mod presets;
mod progress;
mod report;
mod run;
mod saves;
mod settings;
mod title;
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
    /// vcrr.exe changed since the last start (an update).
    updated: AtomicBool,
    /// A preparation's job (stopping it ends vcrr.exe).
    prepare: Mutex<Option<Arc<run::Job>>>,
    /// The player paused the preparation (its end is no error).
    prepare_paused: AtomicBool,
    /// The libraries are being fetched.
    fetching: AtomicBool,
    /// The game runs.
    playing: AtomicBool,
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
        match run::spawn(vcrr, &["nv-profile".into()], &self.places.here, &[]) {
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
        let here = &self.places.here;
        let path = |p: PathBuf| p.to_string_lossy().into_owned();
        let mut env = vec![
            ("VCRR_CACHE_DIR".to_string(), path(self.places.cache())),
            ("VCRR_DATA_DIR".to_string(), path(o.data_folder(here))),
            ("VCRR_DLSS_PATH".to_string(), path(self.places.bin.join("dlss"))),
            ("VCRR_FSR_PATH".to_string(), path(self.places.bin.join("fsr"))),
            ("VCRR_DISPLAY_MODE".to_string(), "borderless".to_string()),
        ];
        if o.resolution != "default" {
            env.push(("VCRR_RESOLUTION".into(), o.resolution.clone()));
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
        if s.console == "series-s" || s.safer {
            a.extend(["--console".into(), "series-s".into()]);
        }
        if o.stream_budget != "default" {
            a.extend(["--stream-budget".into(), o.stream_budget.clone()]);
        }
        a.push("--".into());
        if !s.intro {
            a.push("-skipToIIS".into());
        }
        a
    }

    fn prepared(&self) -> prepared::State {
        prepared::state(&prepared::Seen {
            cache: &self.places.cache(),
            vcrr: self.vcrr_hash.as_deref(),
            driver: &self.hw.driver,
            data: &self.places.data,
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
        let mut lines = presets::by_id(&s.preset)
            .map(|p| presets::title_lines(&presets::for_display(p, self.hw.display), self.hw.nvidia, self.hw.framegen))
            .unwrap_or_default();
        if s.safer {
            lines.push(("texture_detail", presets::SAFER_TEXTURES));
        }
        if lines.is_empty() || title::set(&ini, "picture", &lines).is_err() {
            return false;
        }
        let mut s = s;
        s.preset_pending = false;
        self.store(s).is_ok()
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
    recommended: &'static str,
    presets: Vec<presets::Preset>,
    resolutions: &'static [&'static str],
    vcrr_found: bool,
    source_tree: bool,
    release: String,
    updated: bool,
    prepared: prepared::State,
    libs: libs::Libs,
    package: String,
    /// What the title's `settings.ini` has for the upscaler now (F10 may have changed it).
    title: Option<serde_json::Value>,
}

#[tauri::command]
fn init(app: State<'_, Arc<App>>) -> Init {
    let (options, option_problems) = app.options();
    Init {
        settings: app.settings(),
        options,
        option_problems,
        hw: app.hw.clone(),
        recommended: presets::recommended(app.hw.vram_gb, app.hw.laptop),
        presets: presets::all_for_display(app.hw.display),
        resolutions: &options::RESOLUTIONS,
        vcrr_found: app.places.vcrr.is_some(),
        source_tree: app.places.source_tree.is_some(),
        release: update::current(),
        updated: app.updated.load(Ordering::Relaxed),
        prepared: app.prepared(),
        libs: app.libs(),
        package: app.scrub(&app.places.here.to_string_lossy()),
        title: app.title_ini().map(|ini| {
            let get = |k: &str| title::get(&ini, k).unwrap_or_else(|| "default".into());
            json!({
                "upscaler": get("upscaler"),
                "upscaler_mode": get("upscaler_mode"),
                "frame_generation": get("frame_generation"),
                "frame_rate": get("frame_rate"),
            })
        }),
    }
}

/// The launcher's own choices (language, theme, intro video).
#[tauri::command]
fn save_settings(app: State<'_, Arc<App>>, settings: Settings) -> Res<Settings> {
    let mut s = app.settings();
    s.language = settings.language;
    s.theme = settings.theme;
    s.intro = settings.intro;
    s.wizard_done = settings.wizard_done;
    app.store(s.clone())?;
    Ok(s)
}

/// One line of `options.ini` (frame rate, output size, stream budget), checked as
/// `options.ps1` checks it.
#[tauri::command]
fn set_option(app: State<'_, Arc<App>>, key: String, value: String) -> Res<options::Options> {
    let value = value.trim().to_ascii_lowercase();
    let ok = match key.as_str() {
        "frame_rate" => options::FRAME_RATES.contains(&value.as_str()),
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

/// Picks a preset: the console, `options.ini`'s output size and the title's upscaler lines.
#[tauri::command]
fn apply_preset(app: State<'_, Arc<App>>, id: String) -> Res<Settings> {
    let p = presets::for_display(presets::by_id(&id).ok_or("bad-preset")?, app.hw.display);
    options::set(&app.places.options_ini(), "resolution", p.resolution).map_err(err)?;
    let mut s = app.settings();
    s.preset = p.id.into();
    s.console = p.console.into();
    s.preset_pending = true;
    app.store(s)?;
    app.apply_title_lines();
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
    app.store(s)?;
    if let Some(ini) = app.title_ini() {
        let detail = if on { presets::SAFER_TEXTURES } else { "default" };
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
async fn heap_status(app: State<'_, Arc<App>>) -> Res<heap::Heap> {
    let app = Arc::clone(&app);
    tauri::async_runtime::spawn_blocking(move || app.heap()).await.map_err(err)
}

/// `vcrr nv-profile --mb 1024` as administrator: Windows asks the player first.
#[tauri::command]
async fn heap_fix(app: State<'_, Arc<App>>) -> Res<serde_json::Value> {
    let app = Arc::clone(&app);
    let vcrr = app.places.vcrr.clone().ok_or("no-vcrr")?;
    tauri::async_runtime::spawn_blocking(move || {
        let outcome = heap::run_elevated(&vcrr, "nv-profile --mb 1024", &app.places.here);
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
        let xess_chosen = app.title_ini().and_then(|ini| title::get(&ini, "frame_generator")).is_some_and(|v| v.eq_ignore_ascii_case("xess"));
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
        "issues" => format!("https://github.com/{}/issues", update::REPO),
        "releases" => format!("https://github.com/{}/releases", update::REPO),
        "repo" => format!("https://github.com/{}", update::REPO),
        "support" => "https://ko-fi.com/sh4rron".to_string(),
        "logs" => {
            let _ = std::fs::create_dir_all(app.places.logs());
            app.places.logs().to_string_lossy().into_owned()
        }
        "package" => app.places.here.to_string_lossy().into_owned(),
        "options" => app.places.options_ini().to_string_lossy().into_owned(),
        _ => return false,
    };
    run::open(&target)
}

/// The command Play runs, for the Advanced page.
#[tauri::command]
fn play_command(app: State<'_, Arc<App>>) -> String {
    let exe = app.game_exe().unwrap_or_else(|| PathBuf::from("<game>"));
    let mut text = String::new();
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

/// Graphics preparation: the pipeline preload run (`VCRR_PRELOAD=1`) with this start's
/// settings; it makes the pipelines, writes them and leaves before any input.
#[tauri::command]
fn prepare_start(handle: AppHandle, app: State<'_, Arc<App>>) -> Res<()> {
    let app = Arc::clone(&app);
    if app.prepare.lock().unwrap().is_some() || app.playing.load(Ordering::Relaxed) {
        return Err("busy".into());
    }
    let vcrr = app.places.vcrr.clone().ok_or("no-vcrr")?;
    let exe = app.game_exe().ok_or("no-game")?;
    let mut env = app.env();
    env.push(("VCRR_PRELOAD".into(), "1".into()));
    let _ = std::fs::create_dir_all(app.places.cache());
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
        let tail = pump_log(rx, &log, |line| {
            if tracker.line(line) {
                let _ = handle.emit("prepare", json!({ "state": "progress", "progress": tracker.progress() }));
            }
            *shared.lock().unwrap() = tracker.progress();
        });
        ticking.store(false, Ordering::Relaxed);
        let status = child.wait().ok();
        *app.prepare.lock().unwrap() = None;
        let done = tracker.done() && status.is_some_and(|s| s.success());
        if done && let Some(hash) = &app.vcrr_hash {
            let _ = prepared::finished(&app.places.data, hash, &app.hw.driver, &app.places.cache(), tracker.elapsed_s());
        }
        let error = if done || app.prepare_paused.load(Ordering::SeqCst) { None } else { errors::classify(status.and_then(|s| s.code()), &tail) };
        let details = app.scrub(report::tail(&tail, 6000));
        let _ = std::fs::write(app.log_path("prepare"), app.scrub(&tail));
        let _ = handle.emit(
            "prepare",
            json!({ "state": if done { "done" } else { "stopped" }, "error": error, "details": details, "minutes": tracker.elapsed_s() / 60, "prepared": app.prepared() }),
        );
    });
    Ok(())
}

/// WebView2's switches: Tauri's own (`--disable-features=...`) plus what keeps a page this simple
/// light: software drawing instead of a GPU process, one renderer, and no background downloads.
const WEBVIEW_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
    --disable-gpu --disable-gpu-compositing --renderer-process-limit=1 --no-first-run \
    --disable-background-networking --disable-component-update --disable-extensions";

/// Makes the window again (after a game), or brings it forward.
fn show_window(handle: &AppHandle) {
    if let Some(w) = handle.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    // WebView2 keeps its profile in the package (launcher-data), not in the user's AppData.
    let data = handle.state::<Arc<App>>().places.data.join("webview");
    if let Some(config) = handle.config().app.windows.first()
        && let Ok(builder) = tauri::WebviewWindowBuilder::from_config(handle, config)
    {
        let _ = builder.data_directory(data).additional_browser_args(WEBVIEW_ARGS).build();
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
        if !skip("libs") && gate.hw.nvidia && gate.libs().get("dlss").is_some_and(|s| !s.found()) {
            return Some("no-dlss");
        }
        if !skip("heap") && gate.hw.nvidia && gate.heap() == heap::Heap::Needed {
            return Some("heap");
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
        let vcrr = app.places.vcrr.clone().ok_or("no-vcrr")?;
        let exe = app.game_exe().ok_or("no-game")?;
        let (_, problems) = app.options();
        if !problems.is_empty() {
            return Err("bad-options".to_string());
        }
        if app.settings().preset_pending {
            app.apply_title_lines();
        }
        app.backup_saves("play");
        for d in [app.places.cache(), app.data_folder()] {
            let _ = std::fs::create_dir_all(d);
        }
        run::spawn(&vcrr, &app.run_args(&exe), &app.places.here, &app.env()).map_err(err)
    })();
    let (mut child, rx) = match started {
        Ok(c) => c,
        Err(e) => {
            app.playing.store(false, Ordering::SeqCst);
            return Err(e);
        }
    };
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
    for f in ["shaders", "pipelines"] {
        let dir = app.places.cache().join(f);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(err)?;
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct UpdateInfo {
    current: String,
    /// A newer release, when there is one.
    release: Option<update::Release>,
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
    Ok(UpdateInfo {
        current: update::current(),
        release,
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
    app.backup_saves("update");
    let (here, data) = (app.places.here.clone(), app.places.data.clone());
    tauri::async_runtime::spawn_blocking(move || update::install(&release, &here, &data))
        .await
        .map_err(err)?
        .map_err(|e| app.scrub(&format!("{e:#}")))?;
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
        add(&app.places.options_ini(), "options.ini".into());
        if let Ok(dir) = std::fs::read_dir(app.data_folder()) {
            for title in dir.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.is_dir()) {
                let id = title.file_name().unwrap_or_default().to_string_lossy().into_owned();
                add(&title.join("settings.ini"), format!("{id}-settings.ini"));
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
    let exe = app.game_exe().unwrap_or_else(|| PathBuf::from("<game>"));
    format!("vcrr.exe {}", app.run_args(&exe).join(" "))
}

fn main() {
    let places = Places::find();
    let mut settings = Settings::load(&places.data);
    let hw = hw::detect();
    let vcrr_hash = places.vcrr.as_deref().and_then(|v| game::hash_file(v).ok());
    let updated = matches!((&settings.vcrr_hash, &vcrr_hash), (Some(old), Some(new)) if old != new);
    if settings.vcrr_hash.is_none() && vcrr_hash.is_some() {
        settings.vcrr_hash = vcrr_hash.clone();
        let _ = settings.save(&places.data);
    }
    let app = Arc::new(App {
        places,
        settings: Mutex::new(settings),
        hw,
        game: Mutex::new(None),
        vcrr_hash,
        updated: AtomicBool::new(updated),
        prepare: Mutex::new(None),
        prepare_paused: AtomicBool::new(false),
        fetching: AtomicBool::new(false),
        playing: AtomicBool::new(false),
        game_end: Mutex::new(None),
    });
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app)
        .setup(|app| {
            show_window(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            init,
            save_settings,
            set_option,
            pick_folder,
            check_game,
            apply_preset,
            set_console,
            set_safer,
            libs_status,
            fetch_libs,
            heap_status,
            heap_fix,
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
            if let tauri::RunEvent::ExitRequested { code: None, api, .. } = event
                && handle.state::<Arc<App>>().playing.load(Ordering::SeqCst)
            {
                api.prevent_exit();
            }
        });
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
