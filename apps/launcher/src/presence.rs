//! What the Community shows beside a signed-in player: "in game" while VCRR runs, and the song
//! Spotify plays when the player turned that on. The launcher's window is gone while the game
//! runs, so this process reports then: one small request every few minutes, nothing per frame.
//! The song is the title of Spotify's own window ("Artist - Song"), read only when asked.

use std::time::Duration;

/// How often presence is reported when nothing changed; the server lets a report stand ten minutes.
pub const EVERY: Duration = Duration::from_secs(240);
/// How often Spotify is looked at while the launcher window is open (nothing is sent unless changed).
pub const LOOK: Duration = Duration::from_secs(15);
/// How often presence checks while the game is running (keeps launcher background CPU near zero).
pub const LOOK_IN_GAME: Duration = Duration::from_secs(30);
/// How far a song may be from where the last report puts it before it is reported again (a seek).
pub const DRIFT_MS: u64 = 2000;

/// Whether what plays now differs from the last report, `since_ms` after it: another song, a
/// pause or start, or a seek (the position off from the report's by more than [`DRIFT_MS`]).
pub fn changed(last: Option<&Playing>, now: Option<&Playing>, since_ms: u64) -> bool {
    match (last, now) {
        (None, None) => false,
        (Some(a), Some(b)) if a.song == b.song => {
            let expected = (a.pos_ms + since_ms).min(a.len_ms.max(a.pos_ms));
            a.len_ms != b.len_ms || expected.abs_diff(b.pos_ms) > DRIFT_MS
        }
        _ => true,
    }
}

/// Where and as whom to report, from the Community page.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub server: String,
    pub token: String,
    pub spotify: bool,
}

/// The song in a window title of `exe`: Spotify's main window is titled "Artist - Song" while
/// something plays, and "Spotify", "Spotify Premium" or "Spotify Free" when paused.
pub fn song_of(exe: &str, title: &str) -> Option<String> {
    let title = title.trim();
    (exe.eq_ignore_ascii_case("spotify.exe") && title.contains(" - ") && !title.to_ascii_lowercase().starts_with("spotify"))
        .then(|| title.chars().take(140).collect())
}

/// A song Spotify plays: "Artist - Title", and where it is in it (0 when not known).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Playing {
    pub song: String,
    pub pos_ms: u64,
    pub len_ms: u64,
}

/// Windows' FILETIME of now (100 ns since 1601), as the media session dates its updates.
fn filetime_now() -> i64 {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    (unix.as_nanos() / 100) as i64 + 116_444_736_000_000_000
}

/// Where a playing song is now: its reported position, moved on by the time since that report,
/// within its length (all in 100 ns units, as the media session gives them).
pub fn position_now(position: i64, updated: i64, now: i64, length: i64, playing: bool) -> i64 {
    let moved = if playing && updated > 0 { (now - updated).max(0) } else { 0 };
    let pos = position.max(0) + moved;
    if length > 0 { pos.min(length) } else { pos }
}

/// What Spotify plays, from Windows' media sessions (the volume flyout's source): its title,
/// artist and timeline; or from its window's title when it has no session.
pub fn spotify_playing() -> Option<Playing> {
    session_playing().or_else(|| spotify_now().map(|song| Playing { song, pos_ms: 0, len_ms: 0 }))
}

#[cfg(windows)]
fn session_playing() -> Option<Playing> {
    use windows::Media::Control::{GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status};
    let manager = Manager::RequestAsync().ok()?.join().ok()?;
    let sessions = manager.GetSessions().ok()?;
    for session in sessions {
        let app = session.SourceAppUserModelId().map(|s| s.to_string_lossy()).unwrap_or_default();
        if !app.to_ascii_lowercase().contains("spotify") {
            continue;
        }
        let playing = session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == Status::Playing);
        if !playing {
            return None;
        }
        let props = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let title = props.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
        let artist = props.Artist().map(|s| s.to_string_lossy()).unwrap_or_default();
        if title.trim().is_empty() {
            return None;
        }
        let song: String = if artist.trim().is_empty() { title } else { format!("{artist} - {title}") }.chars().take(140).collect();
        let (pos_ms, len_ms) = session
            .GetTimelineProperties()
            .ok()
            .and_then(|t| {
                let length = t.EndTime().ok()?.Duration - t.StartTime().ok()?.Duration;
                let pos = position_now(t.Position().ok()?.Duration, t.LastUpdatedTime().ok()?.UniversalTime, filetime_now(), length, true);
                Some(((pos / 10_000) as u64, (length.max(0) / 10_000) as u64))
            })
            .unwrap_or((0, 0));
        return Some(Playing { song, pos_ms, len_ms });
    }
    None
}

#[cfg(not(windows))]
fn session_playing() -> Option<Playing> {
    None
}

/// What Spotify's window title says it plays, if it runs and plays.
#[cfg(windows)]
pub fn spotify_now() -> Option<String> {
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetWindowThreadProcessId};
    use windows::core::PWSTR;

    extern "system" fn visit(hwnd: HWND, found: LPARAM) -> windows::core::BOOL {
        let mut buf = [0u16; 256];
        // SAFETY: a window handle from the enumeration, a buffer of ours.
        let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if n <= 0 {
            return true.into();
        }
        let title = String::from_utf16_lossy(&buf[..n as usize]);
        if !title.contains(" - ") {
            return true.into();
        }
        let mut pid = 0;
        // SAFETY: as above.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        // SAFETY: a query-only handle, closed below.
        let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
            return true.into();
        };
        let mut path = [0u16; 520];
        let mut len = path.len() as u32;
        // SAFETY: `path` holds `len` u16s.
        let ok = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len) }.is_ok();
        // SAFETY: opened above.
        let _ = unsafe { CloseHandle(process) };
        if !ok {
            return true.into();
        }
        let full = String::from_utf16_lossy(&path[..len as usize]);
        let exe = full.rsplit(['\\', '/']).next().unwrap_or_default();
        if let Some(song) = song_of(exe, &title) {
            // SAFETY: `found` points at the caller's Option, which outlives the enumeration.
            unsafe { *(found.0 as *mut Option<String>) = Some(song) };
            return false.into();
        }
        true.into()
    }
    let mut found: Option<String> = None;
    // SAFETY: the callback only writes `found`, which outlives the call.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&raw mut found as isize)) };
    found
}

#[cfg(not(windows))]
pub fn spotify_now() -> Option<String> {
    None
}

/// The request body.
pub fn body(game: bool, playing: Option<&Playing>) -> String {
    match playing {
        Some(p) => serde_json::json!({ "game": game, "song": p.song, "pos": p.pos_ms, "len": p.len_ms }),
        None => serde_json::json!({ "game": game, "song": "" }),
    }
    .to_string()
}

/// One report, through Windows' own curl.exe; the token goes on its standard input, not its
/// command line.
pub fn report(cfg: &Config, game: bool, playing: Option<&Playing>) {
    use std::io::Write;
    if !cfg.server.starts_with("https://") {
        return;
    }
    let quoted = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let config = format!(
        "url = \"{}/api/presence\"\nrequest = \"POST\"\nheader = \"Authorization: Bearer {}\"\nheader = \"Content-Type: application/json\"\ndata = \"{}\"\n",
        quoted(&cfg.server),
        quoted(&cfg.token),
        quoted(&body(game, playing)),
    );
    let mut cmd = std::process::Command::new("curl.exe");
    cmd.args(["-fsS", "--max-time", "15", "-o", "NUL", "-K", "-"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    crate::run::hide_window(&mut cmd);
    if let Ok(mut child) = cmd.spawn() {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(config.as_bytes());
        }
        let _ = child.wait();
    }
}

/// The launcher's presence, for as long as it runs: every [`LOOK`] it reads Spotify (when the
/// player shares it) and whether the game runs, and reports when that changed ([`changed`]), when
/// the sign-in changed, or [`EVERY`] at the latest. `config` is the Community page's sign-in.
pub fn run(config: impl Fn() -> Option<Config>, in_game: impl Fn() -> bool) {
    let mut last: Option<(Config, bool, Option<Playing>, std::time::Instant)> = None;
    loop {
        let game = in_game();
        std::thread::sleep(if game { LOOK_IN_GAME } else { LOOK });
        let Some(cfg) = config() else {
            last = None;
            continue;
        };
        let game = in_game();
        // While in game, use lightweight WinRT media session only (skip EnumWindows/OpenProcess).
        let playing = if !cfg.spotify {
            None
        } else if game {
            session_playing()
        } else {
            spotify_playing()
        };
        let due = match &last {
            None => true,
            Some((c, g, p, at)) => {
                *c != cfg || *g != game || at.elapsed() >= EVERY || changed(p.as_ref(), playing.as_ref(), at.elapsed().as_millis() as u64)
            }
        };
        if due {
            report(&cfg, game, playing.as_ref());
            last = Some((cfg, game, playing, std::time::Instant::now()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_spotifys_playing_title_is_a_song() {
        assert_eq!(song_of("Spotify.exe", "Daft Punk - One More Time").as_deref(), Some("Daft Punk - One More Time"));
        assert_eq!(song_of("Spotify.exe", "Spotify Premium"), None);
        assert_eq!(song_of("Spotify.exe", "Spotify - Web Player"), None);
        assert_eq!(song_of("chrome.exe", "Daft Punk - One More Time"), None);
        assert_eq!(song_of("Spotify.exe", &format!("a - {}", "b".repeat(300))).map(|s| s.chars().count()), Some(140));
    }

    #[test]
    fn the_body_says_game_song_and_where_it_is() {
        let p = Playing { song: "a - \"b\"".into(), pos_ms: 83_000, len_ms: 225_000 };
        assert_eq!(body(true, Some(&p)), r#"{"game":true,"len":225000,"pos":83000,"song":"a - \"b\""}"#);
        assert_eq!(body(false, None), r#"{"game":false,"song":""}"#);
    }

    #[test]
    fn a_report_is_due_on_another_song_a_pause_or_a_seek_only() {
        let at = |pos_ms| Playing { song: "a - b".into(), pos_ms, len_ms: 200_000 };
        assert!(!changed(Some(&at(10_000)), Some(&at(15_000)), 5_000), "played on");
        assert!(!changed(Some(&at(10_000)), Some(&at(16_500)), 5_000), "within the drift");
        assert!(changed(Some(&at(10_000)), Some(&at(60_000)), 5_000), "seek forward");
        assert!(changed(Some(&at(10_000)), Some(&at(1_000)), 5_000), "seek back");
        assert!(!changed(Some(&at(199_000)), Some(&at(200_000)), 5_000), "held at the end");
        let other = Playing { song: "c - d".into(), pos_ms: 15_000, len_ms: 200_000 };
        assert!(changed(Some(&at(10_000)), Some(&other), 5_000), "another song");
        assert!(changed(Some(&at(10_000)), None, 5_000), "paused");
        assert!(changed(None, Some(&at(0)), 5_000), "started");
        assert!(!changed(None, None, 5_000));
    }

    #[test]
    fn a_playing_songs_position_moves_on_from_its_last_report() {
        let s = 10_000_000; // one second in 100 ns
        assert_eq!(position_now(10 * s, 100 * s, 103 * s, 200 * s, true), 13 * s);
        assert_eq!(position_now(10 * s, 100 * s, 103 * s, 200 * s, false), 10 * s, "paused");
        assert_eq!(position_now(199 * s, 100 * s, 110 * s, 200 * s, true), 200 * s, "not past the end");
        assert_eq!(position_now(10 * s, 0, 110 * s, 0, true), 10 * s, "no update time");
    }
}
