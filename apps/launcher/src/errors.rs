//! What went wrong when the game closed, in words a player can act on. The window has the text
//! for each key (`error.<key>.*`); the raw lines go behind "Show details".

/// The key for the end of a run: `None` for a normal quit (exit code 0). Only warnings, errors
/// and the launcher's own plain lines are looked at: the game log's INFO lines name Streamline,
/// memory and the like in good runs too.
pub fn classify(exit_code: Option<i32>, output: &str) -> Option<&'static str> {
    if exit_code == Some(0) {
        return None;
    }
    let text: String = output
        .lines()
        .filter(|l| !l.contains(" INFO ") && !l.contains(" DEBUG ") && !l.contains(" TRACE "))
        .collect::<Vec<_>>()
        .join("\n")
        .to_ascii_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| text.contains(n));
    // The long-session stop on 8 GB cards: video memory over its budget, then a command list the
    // driver refuses (log ends with `a host command list did not close (0x80070057)`).
    if has(&["exceeded vram budget", "a host command list did not close", "over budget"]) {
        return Some("vram");
    }
    if has(&["0x8007000e", "out of memory", "commit left", "host memory pressure", "not enough memory"]) {
        return Some("memory");
    }
    if has(&["device removed", "device_removed", "0x887a0005", "0x887a0006", "0x887a0020", "device hung"]) {
        return Some("gpu");
    }
    if has(&["needs 6.6", "shader model"]) && has(&["windows 10", "agility"]) {
        return Some("windows");
    }
    if has(&["sl.interposer", "streamline", "nvngx_dlss", "dlss"]) && has(&["could not", "failed", "error"]) {
        return Some("dlss");
    }
    if has(&["game_scarlett_master.exe"]) && has(&["no such file", "not found", "cannot find", "could not open"]) {
        return Some("game");
    }
    match exit_code {
        Some(0) => None,
        _ => Some("crash"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_endings() {
        assert_eq!(classify(Some(0), "bye"), None);
        // A good run's log names Streamline and errors in INFO lines; a clean exit is never one.
        assert_eq!(classify(Some(0), "WARN Streamline error 0x8007000E"), None);
        assert_eq!(
            classify(Some(3), "2026-12-01T16:36:49Z  INFO vcrr_gpu::streamline: Streamline loaded, no error"),
            Some("crash")
        );
        assert_eq!(classify(Some(1), "WARN no shared buffer ... 0x8007000E"), Some("memory"));
        assert_eq!(classify(None, "DXGI_ERROR_DEVICE_REMOVED (0x887A0005)"), Some("gpu"));
        assert_eq!(
            classify(Some(1), "This is Windows 10: its own Direct3D 12 refuses ... shader model 6.6 needs 6.6"),
            Some("windows")
        );
        assert_eq!(classify(Some(-1073741819), "nothing known"), Some("crash"));
        assert_eq!(
            classify(Some(1), "2026-12-01T17:30:00Z ERROR vcrr_gpu::host: a host command list did not close (0x80070057)"),
            Some("vram")
        );
    }
}
