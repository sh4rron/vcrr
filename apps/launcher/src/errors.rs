//! What went wrong when the game closed, in words a player can act on. The window has the text
//! for each key (`error.<key>.*`); the raw lines go behind "Show details".

/// `text` without the colour codes the game writes around a line's time and level.
pub(crate) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("\u{1b}[") {
        out.push_str(&rest[..at]);
        let code = &rest[at + 2..];
        rest = code.find(|c: char| ('@'..='~').contains(&c)).map_or("", |end| &code[end + 1..]);
    }
    out.push_str(rest);
    out
}

/// The key for the end of a run: `None` for a normal quit (exit code 0). Only warnings, errors
/// and the launcher's own plain lines are looked at: the game log's INFO lines name Streamline,
/// memory and the like in good runs too.
pub fn classify(exit_code: Option<i32>, output: &str) -> Option<&'static str> {
    if exit_code == Some(0) {
        return None;
    }
    let output = plain(output);
    let text: String = output
        .lines()
        .filter(|l| !l.contains(" INFO ") && !l.contains(" DEBUG ") && !l.contains(" TRACE "))
        .collect::<Vec<_>>()
        .join("\n")
        .to_ascii_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| text.contains(n));
    // Both in one line: the settings at the top name DLSS in every run, and Streamline misses a
    // tag now and then in good ones.
    let line_has = |what: &[&str], how: &[&str]| {
        text.lines().any(|l| what.iter().any(|w| l.contains(w)) && how.iter().any(|h| l.contains(h)) && !l.contains("global tag"))
    };
    // The long-session stop on 8 GB cards: video memory over its budget, then a command list the
    // driver refuses (log ends with `a host command list did not close (0x80070057)`).
    if has(&["exceeded vram budget", "a host command list did not close", "over budget"]) {
        return Some("vram");
    }
    if has(&["0x8007000e", "out of memory", "commit left", "host memory pressure", "not enough memory"]) {
        return Some("memory");
    }
    if has(&["device removed", "device_removed", "0x887a0005", "0x887a0006", "0x887a0020", "device hung", "graphics driver failed"]) {
        return Some("gpu");
    }
    // Not just "Windows 10": every log names Windows 11 "Windows 10.0" at its top.
    if has(&["needs 6.6", "this is windows 10"]) {
        return Some("windows");
    }
    if line_has(&["sl.interposer", "streamline", "nvngx_dlss", "dlss"], &["could not", "failed", "error"]) {
        return Some("dlss");
    }
    if line_has(&["game_scarlett_master.exe", "the game cannot start"], &["no such file", "not found", "cannot find", "could not open", "cannot open"]) {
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
        assert_eq!(classify(Some(3), "the graphics driver failed inside Present, 3 times in a row (0x80004004)"), Some("gpu"));
        assert_eq!(classify(Some(1), "WARN vcrr_gpu::streamline: sl.interposer.dll could not be loaded"), Some("dlss"));
        // A crash on Windows 11, with the colours the log is written in.
        assert_eq!(
            classify(
                Some(3),
                "os             Windows 10.0 build 26300\n\
                 settings       settings.ini: upscaler=dlss\n\
                 \u{1b}[2m2026-12-20T20:17:31Z\u{1b}[0m \u{1b}[31mERROR\u{1b}[0m streamline: Failed to find global tag 'kBufferTypeDepth'\n\
                 \u{1b}[2m2026-12-20T20:17:29Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m \u{1b}[2mvcrr_gpu::shader_replace\u{1b}[0m: shader model 6.10 supported=false\n\
                 \u{1b}[2m2026-12-20T20:17:30Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m \u{1b}[2mvcrr_gpu::streamline\u{1b}[0m: Streamline: no error, 0 over budget\n\
                 Fatal (internal) error in decode_indices.c, line 82"
            ),
            Some("crash")
        );
        assert_eq!(
            classify(Some(1), "2026-12-01T17:30:00Z ERROR vcrr_gpu::host: a host command list did not close (0x80070057)"),
            Some("vram")
        );
    }
}
