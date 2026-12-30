//! The key for a screenshot: the window's picture as a PNG file, where upstream puts its own. (Folder, names and key are upstream's: `upstream-hle`
//! `modules/display.rs`, GPL-3.0-or-later.)
//!
//! `VCRR_SCREENSHOT_DIR`: `upstream` (its folder `screenshots`), `pictures`, `captures`, or a folder; without it the setting `screenshot_folder` says it.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

use windows_sys::Win32::System::SystemInformation::GetLocalTime;

use crate::panels;
use crate::render::pictures;

/// One is under way: until it is written there is no other.
static UNDER_WAY: AtomicBool = AtomicBool::new(false);
const WAITS: Duration = Duration::from_secs(10);

fn folder() -> Option<PathBuf> {
    let of = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = crate::settings::home();
    let set = std::env::var("VCRR_SCREENSHOT_DIR").ok().filter(|set| !set.trim().is_empty());
    folder_for(Some(set.as_deref().unwrap_or(crate::settings::screenshot_folder())), of("USERPROFILE"), home)
}

fn folder_for(set: Option<&str>, profile: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    match set.map(str::trim).unwrap_or_default() {
        "" | "vcrr" => home.map(|home| home.join("screenshots")),
        "pictures" => profile.map(|own| own.join("Pictures").join("VCRR")),
        "captures" => profile.map(|own| own.join("Videos").join("Captures")),
        path => Some(PathBuf::from(path)),
    }
}

/// A name nothing in `folder` has yet, for a picture taken at `time`.
fn name(folder: &Path, time: &str) -> Option<PathBuf> {
    let of = |n| folder.join(if n == 0 { format!("VCRR_{time}.png") } else { format!("VCRR_{time}_{n}.png") });
    (0..1000).map(of).find(|path| !path.exists())
}

fn time() -> String {
    // SAFETY: plain numbers, filled in by a plain question.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    format!("{:04}-{:02}-{:02}_{:02}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Whether this key is the one for it.
pub(crate) fn is_key(vk: usize) -> bool {
    vcrr_input::screenshot_keys().iter().any(|&key| usize::from(key) == vk)
}

/// Takes one of what is shown now, and says so when it is there. Nobody waits for it.
pub(crate) fn take() {
    if UNDER_WAY.swap(true, Relaxed) {
        return;
    }
    let work = || {
        match taken() {
            Ok(path) => panels::notice("Screenshot", path.file_name().unwrap_or_default().to_string_lossy()),
            Err(why) => {
                tracing::warn!("screenshot: {why}");
                panels::notice("Screenshot", format!("not taken: {why}"));
            }
        }
        UNDER_WAY.store(false, Relaxed);
    };
    if let Err(e) = std::thread::Builder::new().name("pc-screenshot".into()).spawn(work) {
        tracing::warn!("screenshot: {e}");
        UNDER_WAY.store(false, Relaxed);
    }
}

/// Photo Mode takes one of the next picture shown, as `path`; nobody waits for it, and it is said when it is there.
pub(crate) fn photo(path: PathBuf) {
    let folder = path.parent().unwrap_or(Path::new("."));
    if let Err(e) = std::fs::create_dir_all(folder) {
        tracing::warn!("photo: {}: {e}", folder.display());
    }
    pictures::want_next(&path);
    let work = move || {
        match written(&path) {
            Ok(()) => {
                let profile = std::env::var_os("USERPROFILE").unwrap_or_default();
                let short = path.strip_prefix(&profile).unwrap_or(&path);
                panels::notice("Photo saved", short.to_string_lossy());
            }
            Err(why) => {
                tracing::warn!("photo: {why}");
                panels::notice("Photo", format!("not saved: {why}"));
            }
        }
    };
    if let Err(e) = std::thread::Builder::new().name("pc-photo".into()).spawn(work) {
        tracing::warn!("photo: {e}");
    }
}

fn taken() -> Result<PathBuf, String> {
    let folder = folder().ok_or("there is no folder for it")?;
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let path = name(&folder, &time()).ok_or("every name for it is taken")?;
    pictures::want(&path);
    written(&path).map(|()| path)
}

/// Waits until the picture that was asked for is there.
fn written(path: &Path) -> Result<(), String> {
    let every = Duration::from_millis(20);
    for _ in 0..WAITS.as_millis() / every.as_millis() {
        if let Some(done) = pictures::there(path) {
            done?;
            tracing::info!("screenshot: {}", path.display());
            return Ok(());
        }
        std::thread::sleep(every);
    }
    Err("no picture came".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_where_upstreams_go() {
        let of = |set| folder_for(set, Some("U".into()), Some("H".into())).unwrap();
        assert_eq!([of(None), of(Some(" ")), of(Some("vcrr"))], [(); 3].map(|()| Path::new("H").join("screenshots")));
        assert_eq!(of(Some("pictures")), Path::new("U").join("Pictures").join("VCRR"));
        assert_eq!(of(Some("captures")), Path::new("U").join("Videos").join("Captures"));
        assert_eq!(of(Some(r"D:\Shots")), Path::new(r"D:\Shots"));
        assert_eq!(folder_for(None, Some("U".into()), None), None);
    }

    #[test]
    fn a_second_one_has_a_name_of_its_own() {
        let folder = std::env::temp_dir().join(format!("vcrr-shots-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let first = name(&folder, "2026-12-17_16-35-12").unwrap();
        assert_eq!(first.file_name().unwrap(), "VCRR_2026-12-17_16-35-12.png");
        std::fs::write(&first, b"").unwrap();
        assert_eq!(name(&folder, "2026-12-17_16-35-12").unwrap().file_name().unwrap(), "VCRR_2026-12-17_16-35-12_1.png");
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(time().len(), 19);
    }
}
