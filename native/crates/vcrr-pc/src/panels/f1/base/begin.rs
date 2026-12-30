//! Rows of the menu's own file that a part of this program reads when it begins, from the variable that is its switch: the menu's file says it unless
//! somebody has said it outside. They count from the next start on.
use std::path::Path;

/// The rows, the variables, and what the variable gets for a value of the row where that is another text.
const ROWS: &[(&str, &str, &[(&str, &str)])] = &[
    ("fg_backend", "VCRR_FG_BACKEND", &[]),
    ("hdr_max_nits", "VCRR_HDR_MAX_NITS", &[]),
    ("perf_overlay", "VCRR_PERF_OVERLAY", &[]),
    ("cutscene_bars", "VCRR_CUTSCENE_BARS", &[]),
    ("aniso", "VCRR_ANISO", &[]),
    ("tearing", "VCRR_NO_TEARING", &[("0", "1"), ("1", "0")]),
    ("achievements", "VCRR_ACHIEVEMENTS", &[]),
    ("dlc_owned", "VCRR_DLC_OWNED", &[]),
    ("record_guard", "VCRR_RECORD_GUARD", &[]),
    ("recording_threads", "VCRR_SUBRENDER_WORKERS", &[("title", "5")]),
    ("stream_budget", "VCRR_STREAM_BUDGET_MB", &[]),
    ("prompts", "VCRR_PROMPTS", &[]),
    ("dualsense", "VCRR_DUALSENSE", &[]),
    ("ds_triggers", "VCRR_DS_TRIGGERS", &[]),
    ("ds_trigger_strength", "VCRR_DS_TRIGGER_STRENGTH", &[]),
    ("ds_trigger_strength_left", "VCRR_DS_TRIGGER_STRENGTH_LEFT", &[]),
    ("ds_trigger_strength_right", "VCRR_DS_TRIGGER_STRENGTH_RIGHT", &[]),
    ("ds_lightbar", "VCRR_DS_LIGHTBAR", &[]),
    ("ds_haptics", "VCRR_DS_HAPTICS", &[]),
    ("haptics_gain", "VCRR_HAPTICS_GAIN_DB", &[]),
    ("map_key_speed", "VCRR_KEY_STICK_MENU", &[]),
];

/// What the row "Controls" asks of the parts that read pads and keys.
const CONTROLS: &[(&str, &[(&str, &str)])] =
    &[("mnk", &[("VCRR_MNK", "1"), ("VCRR_NO_PADS", "1")]), ("pad", &[("VCRR_MNK", "0")]), ("dualsense", &[("VCRR_MNK", "0"), ("VCRR_DUALSENSE", "1"), ("VCRR_PROMPTS", "playstation")])];

pub(crate) fn has(row: &str) -> bool {
    row == "controls" || ROWS.iter().any(|r| r.0 == row)
}

/// What the row's variable gets.
fn said(row: usize, value: &str) -> String {
    let (.., texts) = ROWS[row];
    texts.iter().find(|(of, _)| *of == value).map_or(value, |(_, text)| text).to_owned()
}

/// Sets a variable that nobody has set outside.
fn give(variable: &'static str, value: &str, why: &str) {
    if std::env::var_os(variable).is_some_and(|v| !v.is_empty()) && !super::super::by_menu(variable) {
        return;
    }
    tracing::info!("menu: {why}: {variable}={value}");
    // SAFETY: Windows has a lock of its own for these.
    unsafe { std::env::set_var(variable, value) };
    super::super::set_by_menu(variable);
}

/// Before those parts begin: the rows as the menu's file has them.
pub(crate) fn rows(settings: &Path) {
    let kept = super::super::menu_values(settings);
    for (i, &(row, variable, _)) in ROWS.iter().enumerate() {
        if let Some(value) = kept.get(row) {
            // Ignore legacy Classic `slproxy` value so Native keeps smart Streamline on-demand + async RR overlap.
            if row == "fg_backend" && value.eq_ignore_ascii_case("slproxy") {
                continue;
            }
            give(variable, &said(i, value), &format!("{row} is kept"));
        }
    }
    let controls = kept.get("controls").and_then(|value| CONTROLS.iter().find(|(of, _)| of == value));
    for (variable, value) in controls.map_or(&[][..], |(_, all)| all) {
        give(variable, value, "controls is kept");
    }
    // (Without pads they stay on, or nothing would be left to play with.)
    if controls.is_none_or(|(of, _)| *of != "mnk") && vcrr_input::kept_in_controls_ini("enabled").is_some_and(|on| matches!(on.trim(), "0" | "off" | "false")) {
        give("VCRR_MNK", "0", "mouse and keyboard are off");
    }
    super::at_once::begins(&kept);
    if let Some(rt) = kept.get("rt_ultra")
        && !rt.is_empty()
        && !rt.eq_ignore_ascii_case("off")
    {
        give("VCRR_RT_ULTRA", rt, "rt_ultra is kept");
    }
    crate::render::generate::rest_in_cutscenes(kept.get("cutscene_gate").is_some_and(|v| v == "1"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_there_and_say_what_the_parts_read() {
        assert!(super::super::super::extra::start("controls").is_some());
        for (row, ..) in ROWS {
            assert!(super::super::super::extra::start(row).is_some(), "{row}");
        }
        let of = |row: &str, value| said(ROWS.iter().position(|r| r.0 == row).unwrap(), value);
        assert!(has("fg_backend"));
        assert_eq!(of("fg_backend", "streamline"), "streamline");
        assert_eq!((of("tearing", "0"), of("recording_threads", "title"), of("stream_budget", "3000")), ("1".into(), "5".into(), "3000".into()));
    }
}
