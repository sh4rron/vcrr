//! Live menu settings cover [`crate::rows`], the F3 panel and controller input.
//! [`begins`] restores their saved values at startup.
use std::collections::BTreeMap;

use vcrr_input::{mnk, pads, ways};

use crate::panels::overlay;
use crate::rows::{self, Does};

/// Rows that are lines of `bindings.ini`, read when the program begins.
pub(crate) fn of_the_mouse(row: &str) -> bool {
    matches!(row, "native_mouse" | "menu_mouse")
}

/// Rows of [`ways`] that the menu's file keeps, not `controls.ini`.
fn of_the_ways(row: &str) -> bool {
    ways::is(row) && !matches!(row, "wheel_invert" | "mouse_linear_look" | "lmb_melee")
}

fn of_the_panel(row: &str) -> bool {
    matches!(row, "panel_corner" | "panel_opacity" | "panel_color" | "panel_small_detail") || row.starts_with("stats_")
}

fn of_the_rows(row: &str) -> bool {
    rows::about(row).is_some_and(|r| matches!(r.does, Does::Now(_)))
}

pub(crate) fn is(row: &str) -> bool {
    of_the_rows(row) || of_the_panel(row) || of_the_mouse(row) || ways::is(row) || matches!(row, "generic_pads" | "hid_pads")
}

/// Why such a row cannot be changed.
pub(crate) fn why(row: &str) -> Option<&'static str> {
    match rows::about(row).map(|r| r.does) {
        Some(Does::Always(why) | Does::Nothing(why)) => Some(why),
        Some(Does::Now(_)) | None => None,
    }
}

/// The variable that says it at the start and comes before the menu's file.
pub(crate) fn variable(row: &str) -> Option<&'static str> {
    rows::about(row).and_then(|r| r.var)
}

/// The value it has, where a key changes it too.
pub(crate) fn now(row: &str) -> Option<&'static str> {
    let said = |on| Some(if on { "1" } else { "0" });
    match row {
        "native_mouse" => said(mnk::native_aim()),
        "menu_mouse" => said(mnk::menu_mouse()),
        _ => rows::is(row),
    }
}

/// It has this value from now on. `false`: it is another's row.
pub(crate) fn set(row: &str, value: &str) -> bool {
    match row {
        "generic_pads" => pads::set_generic(value != "0"),
        "hid_pads" => pads::set_stadia(value != "0"),
        _ if of_the_mouse(row) => {
            let on = value != "0";
            if let Err(why) = if row == "native_mouse" { mnk::set_native_aim(on) } else { mnk::set_menu_mouse(on) } {
                tracing::warn!("menu: {row}: {why}");
            }
        }
        _ if of_the_ways(row) => return ways::say(row, value),
        _ if of_the_rows(row) => return rows::set(row, value),
        _ if of_the_panel(row) => return overlay::set(row, value),
        _ => return false,
    }
    true
}

/// When the program begins: what the menu's file keeps, unless a variable says otherwise.
pub(crate) fn begins(kept: &BTreeMap<String, String>) {
    for o in super::super::extra::STARTS.iter().filter(|o| is(o.key) && !of_the_mouse(o.key)) {
        let outside = variable(o.key).or(o.first).map(crate::settings::variable).and_then(|name| std::env::var(name).ok()).filter(|v| !v.is_empty());
        let said = outside.is_some();
        if let Some(value) = outside.filter(|_| ways::is(o.key)) {
            ways::say(o.key, &value);
        }
        if let Some(value) = kept.get(o.key).filter(|_| !said) {
            set(o.key, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::extra::STARTS;
    use super::*;

    #[test]
    fn fog_filter_is_live_and_kept_in_the_menu() {
        use crate::panels::f1::{State, extra, file, menu, menu_path, menu_values};
        use crate::render::smooth::tests::ONE;

        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let key = "fog_filter";
        let index = extra::start(key).unwrap();
        assert_eq!(STARTS[index].first, Some("VCRR_FOG_FILTER"));
        assert!(extra::live_row(key) && super::super::ready::start(key));
        assert_eq!(now(key), Some("0"));
        assert!(!set(key, "2"));

        let dir = std::env::temp_dir().join(format!("vcrr-fog-menu-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut s = State { path: dir.join("settings.ini"), file: file::File::parse(""), opts: vec![], menu: menu::Menu::default(), live: true };
        extra::set(&mut s, index, 1);
        assert_eq!(now(key), Some("1"));
        let kept = menu_values(&s.path);
        assert_eq!(kept.get(key).map(String::as_str), Some("1"));
        assert!(set(key, "0"));
        begins(&kept);
        assert_eq!(now(key), Some(if extra::fixed(index) { "0" } else { "1" }));
        extra::set(&mut s, index, 0);
        assert_eq!(now(key), Some("0"));
        assert!(!menu_values(&s.path).contains_key(key));
        std::fs::remove_file(menu_path(&s.path)).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn every_value_of_such_a_row_is_one_of_its_part() {
        for o in STARTS {
            let Some(Does::Now(values)) = rows::about(o.key).map(|r| r.does) else { continue };
            let mine: Vec<_> = o.values.iter().map(|v| v.0).collect();
            assert!(mine.iter().all(|v| values.contains(v)), "{}: {mine:?}, there {values:?}", o.key);
            assert_eq!(mine[0], values[0], "{}: what it is by itself", o.key);
        }
        assert!(is("stats_fps") && is("stats_gpu_temp") && why("relay").is_some() && !is("relay"));
    }
}
