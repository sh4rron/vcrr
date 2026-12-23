//! Frame generation as Home offers it before Play: how many frames (`settings.ini`'s
//! `frame_generation`) and which way vcrr drives NVIDIA's frame generation (`menu_style.ini`'s
//! `fg_backend`, read at the game's start). Only counts that run on the card are offered.

use std::path::Path;

/// The ways to drive DLSS frame generation, as the F10 menu's `fg_backend` names them.
/// They give the same frame count; they differ in how frames are paced and buffered.
pub const BACKENDS: [&str; 3] = ["streamline", "slproxy", "ngx"];

/// Intel's generator among the ways: `frame_generator = xess`, on any card. Intel gives 2x off its own cards.
pub const XESS: &str = "xess";

/// The ways Home offers for a card: NVIDIA's three where DLSS generates, else AMD FSR; and Intel XeSS.
pub fn ways(dlss: bool) -> Vec<&'static str> {
    let mut ways = if dlss { BACKENDS.to_vec() } else { vec!["fsr"] };
    ways.push(XESS);
    ways
}

/// The frame counts that run on this card. RTX 40 and 50 cards run DLSS frame generation up
/// to 4x (RTX 40 via the built-in unlocker). Older NVIDIA, AMD and Intel cards get AMD FSR 3.1
/// frame generation (2x).
pub fn counts(nvidia: bool, rtx_generation: Option<u32>) -> &'static [&'static str] {
    match (nvidia, rtx_generation) {
        // RTX 40 too since the unlocker lowers DLSS-G's own count check (`vcrr_gpu::mfg`): measured
        // on an RTX 4060 Laptop, Streamline took 3x and 4x (native_most=5, no refusal).
        (true, Some(g)) if g >= 4 => &["off", "2x", "3x", "4x"],
        _ => &["off", "2x"],
    }
}

/// Which frame generator Home enables on this card: NVIDIA DLSS on RTX 40+, AMD FSR 3.1 otherwise.
pub fn generator(nvidia: bool, rtx_generation: Option<u32>) -> &'static str {
    if nvidia && rtx_generation.is_some_and(|g| g >= 4) { "dlss" } else { "fsr" }
}

/// Whether this card uses NVIDIA's DLSS frame generation (and its Streamline/VCRR backends).
pub fn uses_dlss(nvidia: bool, rtx_generation: Option<u32>) -> bool {
    generator(nvidia, rtx_generation) == "dlss"
}

/// Whether `count` on a card of `rtx_generation` needs the MFG Unlocker (RTX 40 past 2x).
pub fn needs_unlocker(rtx_generation: Option<u32>, count: &str) -> bool {
    rtx_generation == Some(4) && matches!(count, "3x" | "4x" | "5x" | "6x")
}

/// Sets `key = value` in a flat `key = value` file (the F10 menu's `menu_style.ini`): in place
/// where it has the key, else at the end. Every other line is kept.
pub fn set_flat(path: &Path, key: &str, value: &str) -> std::io::Result<()> {
    let old = std::fs::read_to_string(path).unwrap_or_default();
    let mut lines: Vec<String> = old.lines().map(str::to_string).collect();
    let new = format!("{key} = {value}");
    match lines.iter().position(|l| l.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))) {
        Some(i) => lines[i] = new,
        None => lines.push(new),
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, lines.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_counts_the_card_runs_are_offered() {
        assert_eq!(counts(true, Some(5)), ["off", "2x", "3x", "4x"]);
        assert_eq!(counts(true, Some(4)), ["off", "2x", "3x", "4x"]);
        assert_eq!(counts(true, Some(3)), ["off", "2x"]);
        assert_eq!(generator(true, Some(4)), "dlss");
        assert_eq!(generator(true, Some(3)), "fsr");
        assert_eq!(generator(false, None), "fsr");
        assert!(uses_dlss(true, Some(4)) && !uses_dlss(true, Some(3)) && !uses_dlss(false, None));
        assert!(needs_unlocker(Some(4), "3x") && needs_unlocker(Some(4), "4x"));
        assert!(!needs_unlocker(Some(4), "2x") && !needs_unlocker(Some(5), "4x") && !needs_unlocker(None, "3x"));
        assert_eq!(counts(false, None), ["off", "2x"]);
    }

    #[test]
    fn intels_generator_is_offered_on_every_card() {
        assert_eq!(ways(true), ["streamline", "slproxy", "ngx", "xess"]);
        assert_eq!(ways(false), ["fsr", "xess"]);
        // The game takes it by the same name.
        let taken = vcrr_game::settings::SETTINGS.iter().find(|s| s.key == "frame_generator").unwrap();
        for way in [XESS, "dlss", "fsr"] {
            assert!(taken.choices.iter().any(|c| c.text == way), "{way}");
        }
    }

    #[test]
    fn a_flat_file_keeps_its_other_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t").join("menu_style.ini");
        set_flat(&path, "fg_backend", "slproxy").unwrap();
        std::fs::write(&path, "console = series-s\nfg_backend = slproxy\nmfg_unlocker = 1\n").unwrap();
        set_flat(&path, "fg_backend", "ngx").unwrap();
        set_flat(&path, "perf_overlay", "on").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "console = series-s\nfg_backend = ngx\nmfg_unlocker = 1\nperf_overlay = on\n");
    }
}
