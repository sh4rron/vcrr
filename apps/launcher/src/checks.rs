//! The checks before Play, green / yellow / red. Each names a text key the window translates
//! (`check.<id>.<level>`), the values to fill in, and the fix the window offers.

use serde::Serialize;

use crate::game::GameCheck;
use crate::heap::Heap;
use crate::hw::{Drive, Hardware, Power};
use crate::libs::Libs;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Check {
    /// The text key (`check.<id>.<level>` in the window's strings).
    pub id: &'static str,
    /// "ok", "warn" or "bad".
    pub level: &'static str,
    /// Values for the text: `{0}`, `{1}`.
    pub values: Vec<String>,
    /// The fix the window offers: "game", "libs", "heap", "options", "pagefile", "driver",
    /// "ssd", "ram", "power", "plan", "saving", "dgpu" or "".
    pub fix: &'static str,
}

fn check(id: &'static str, level: &'static str, values: Vec<String>, fix: &'static str) -> Check {
    Check { id, level, values, fix }
}

/// NVIDIA drivers older than this one are flagged (late 2024: what the DLSS files the package
/// carries want).
pub const DRIVER_FLOOR: u32 = 566;

/// What the checks look at.
pub struct Seen<'a> {
    pub vcrr_found: bool,
    pub game: Option<&'a GameCheck>,
    pub libs: &'a Libs,
    pub heap: &'a Heap,
    pub hw: &'a Hardware,
    pub drive: Option<&'a Drive>,
    pub power: &'a Power,
    /// The card the last run drew on, from its log.
    pub last_adapter: Option<&'a str>,
    /// What `options.ini` would be refused for.
    pub options: &'a [String],
    /// The F10 menu's frame generator is XeSS (the title's `settings.ini`).
    pub xess_chosen: bool,
}

pub fn all(seen: &Seen) -> Vec<Check> {
    let Seen { vcrr_found, game, libs, heap, hw, drive, power, last_adapter, options, xess_chosen } = *seen;
    let mut out = Vec::new();
    if !vcrr_found {
        out.push(check("vcrr", "bad", vec![], ""));
    }
    out.push(match game.map(|g| g.status) {
        Some("supported") => check("game", "ok", vec![game.and_then(|g| g.build.clone()).unwrap_or_default()], ""),
        Some("untested") => check("game", "warn", vec![], ""),
        Some("incomplete") => check("game_incomplete", "bad", game.map(|g| g.problems.clone()).unwrap_or_default(), "game"),
        _ => check("game", "bad", vec![], "game"),
    });
    if !options.is_empty() {
        out.push(check("options", "bad", options.to_vec(), "options"));
    }
    // The libraries beside vcrr.exe: without DLSS's an RTX card falls back to the title's own
    // upscaler without saying so in the game. GTX (non-RTX NVIDIA) cards use FSR 3.1 instead.
    let missing = |name| libs.get(name).is_none_or(|s| !s.found());
    let needs_dlss = hw.nvidia && !hw.is_gtx();
    out.push(match (missing("dlss"), needs_dlss) {
        (false, _) => check("dlss", "ok", vec![], ""),
        (true, true) => check("dlss", "bad", vec![], "libs"),
        (true, false) => check("dlss", "warn", vec![], "libs"),
    });
    if needs_dlss {
        // Streamline carries DLSS frame generation (RTX 40 and 50) and Reflex.
        out.push(if missing("streamline") { check("streamline", "warn", vec![], "libs") } else { check("streamline", "ok", vec![], "") });
    }
    out.push(match (missing("fsr"), needs_dlss) {
        (false, _) => check("fsr", "ok", vec![], ""),
        (true, false) => check("fsr", "bad", vec![], "libs"),
        (true, true) => check("fsr", "warn", vec![], "libs"),
    });
    // XeSS's: only for a player who picked its frame generation (or has it), not a warning for all.
    match (missing("xess"), xess_chosen) {
        (false, _) => out.push(check("xess", "ok", vec![], "")),
        (true, true) => out.push(check("xess", "warn", vec![], "libs")),
        (true, false) => {}
    }
    match heap {
        Heap::Set => out.push(check("heap", "ok", vec![], "")),
        Heap::Needed => out.push(check("heap", "bad", vec![], "heap")),
        Heap::NotNvidia | Heap::Unknown => {}
    }
    if !hw.gpu.is_empty() {
        let vram = format!("{:.0}", hw.vram_gb);
        out.push(if hw.vram_gb < 3.0 {
            check("gpu", "bad", vec![hw.gpu.clone(), vram], "")
        } else if hw.vram_gb < 7.5 {
            check("gpu", "warn", vec![hw.gpu.clone(), vram], "")
        } else {
            check("gpu", "ok", vec![hw.gpu.clone(), vram], "")
        });
    }
    if let Some(major) = hw.driver_major {
        out.push(if major < DRIVER_FLOOR {
            check("driver", "warn", vec![hw.driver.clone()], "driver")
        } else {
            check("driver", "ok", vec![hw.driver.clone()], "")
        });
    }
    let ram = format!("{:.0}", hw.ram_gb);
    out.push(if hw.ram_gb >= 30.0 {
        check("ram", "ok", vec![ram], "")
    } else if hw.ram_gb >= 15.0 {
        check("ram", "warn", vec![ram], "ram")
    } else {
        check("ram", "bad", vec![ram], "ram")
    });
    // The game commits about 27 GB at its peak: RAM and page file should leave room for that and
    // for Windows and the rest.
    let commit = hw.ram_gb + hw.pagefile_gb;
    let pf = format!("{:.0}", hw.pagefile_gb);
    out.push(if hw.pagefile_managed || commit >= hw.ram_gb + 15.0 || commit >= 60.0 {
        check("pagefile", "ok", vec![pf], "")
    } else {
        check("pagefile", "warn", vec![pf], "pagefile")
    });
    // Laptops: the charger, the power plan, and the card the game really drew on.
    if power.battery {
        out.push(if power.on_battery {
            check("battery", "warn", vec![], "power")
        } else {
            check("battery", "ok", vec![], "")
        });
    }
    if power.plan == "saver" {
        out.push(check("plan", "warn", vec![], "plan"));
    } else if power.held_back {
        out.push(check("saving", "warn", vec![], "saving"));
    }
    if let Some(adapter) = last_adapter.filter(|_| !hw.gpu.is_empty()) {
        // The card the game drew on is the biggest one (the one detected), or a laptop's
        // processor graphics.
        out.push(if adapter.eq_ignore_ascii_case(&hw.gpu) || (hw.nvidia && adapter.to_ascii_lowercase().contains("nvidia")) {
            check("dgpu", "ok", vec![adapter.to_string()], "")
        } else {
            check("dgpu", "bad", vec![adapter.to_string(), hw.gpu.clone()], "dgpu")
        });
    }
    if let Some(d) = drive {
        match d.hdd {
            Some(true) => out.push(check("disk", "bad", vec![], "ssd")),
            Some(false) => out.push(check("disk", "ok", vec![], "")),
            None => {}
        }
        if let Some(free) = d.free_gb.filter(|&f| f < 20.0) {
            out.push(check("space", "warn", vec![format!("{free:.0}")], ""));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::libs::LibSet;

    fn rig() -> Hardware {
        Hardware {
            gpu: "NVIDIA GeForce RTX 4060 Laptop GPU".into(),
            vram_gb: 8.0,
            nvidia: true,
            gtx: false,
            framegen: true,
            native_ready: true,
            driver: "596.21".into(),
            driver_major: Some(596),
            ram_gb: 31.7,
            pagefile_gb: 8.0,
            pagefile_managed: false,
            cores: 16,
            laptop: true,
            display: Some((2560, 1440)),
        }
    }

    fn libs(missing: &[&'static str]) -> Libs {
        Libs {
            sets: crate::libs::SETS.map(|(name, _)| name)
                .into_iter()
                .map(|name| LibSet { name, missing: if missing.contains(&name) { vec!["x.dll"] } else { vec![] } })
                .collect(),
            can_fetch: true,
        }
    }

    #[test]
    fn a_windows_that_saves_power_on_mains_is_said_once() {
        let (hw, l) = (rig(), libs(&[]));
        let ids = |power: Power| -> Vec<&'static str> {
            let checks = all(&Seen {
                vcrr_found: true,
                game: None,
                libs: &l,
                heap: &Heap::Set,
                hw: &hw,
                drive: None,
                power: &power,
                last_adapter: None,
                options: &[],
                xess_chosen: false,
            });
            checks.iter().filter(|c| c.id == "saving" || c.id == "plan").map(|c| c.id).collect()
        };
        let power = |plan: &str, held_back| Power { battery: true, on_battery: false, plan: plan.into(), held_back };
        assert_eq!(ids(power("balanced", true)), ["saving"]);
        assert_eq!(ids(power("saver", true)), ["plan"], "the plan is the reason, and its fix is another");
        assert!(ids(power("balanced", false)).is_empty());
    }

    #[test]
    fn a_laptop_on_battery_on_its_processor_graphics() {
        let hw = rig();
        let drive = Drive { hdd: Some(false), free_gb: Some(300.0) };
        let power = Power { battery: true, on_battery: true, plan: "saver".into(), held_back: false };
        let l = libs(&[]);
        let checks = all(&Seen {
            vcrr_found: true,
            game: None,
            libs: &l,
            heap: &Heap::Set,
            hw: &hw,
            drive: Some(&drive),
            power: &power,
            last_adapter: Some("AMD Radeon 780M Graphics"),
            options: &[],
            xess_chosen: false,
        });
        let level = |id| checks.iter().find(|c| c.id == id).map(|c| c.level);
        assert_eq!(level("vcrr"), None);
        assert_eq!(level("game"), Some("bad"));
        assert_eq!(level("dlss"), Some("ok"));
        assert_eq!(level("heap"), Some("ok"));
        assert_eq!(level("ram"), Some("ok"));
        assert_eq!(level("pagefile"), Some("warn"));
        assert_eq!(level("disk"), Some("ok"));
        assert_eq!(level("space"), None);
        assert_eq!(level("battery"), Some("warn"));
        assert_eq!(level("plan"), Some("warn"));
        assert_eq!(level("dgpu"), Some("bad"));
    }

    #[test]
    fn xess_is_checked_only_for_a_player_who_chose_it_or_has_it() {
        let hw = rig();
        let power = Power::default();
        let level = |missing: &[&'static str], xess_chosen| {
            let l = libs(missing);
            let seen = Seen {
                vcrr_found: true,
                game: None,
                libs: &l,
                heap: &Heap::Set,
                hw: &hw,
                drive: None,
                power: &power,
                last_adapter: None,
                options: &[],
                xess_chosen,
            };
            all(&seen).into_iter().find(|c| c.id == "xess").map(|c| (c.level, c.fix))
        };
        assert_eq!(level(&["xess"], false), None);
        assert_eq!(level(&["xess"], true), Some(("warn", "libs")));
        assert_eq!(level(&[], false), Some(("ok", "")));
    }

    #[test]
    fn missing_libraries_the_heap_and_an_old_driver() {
        let hw = Hardware { ram_gb: 15.8, driver_major: Some(551), driver: "551.86".into(), laptop: false, ..rig() };
        let l = libs(&["dlss", "streamline"]);
        let power = Power::default();
        let bad_options = vec!["frame_rate is default, 30, 40 or 60, not 45".to_string()];
        let checks = all(&Seen {
            vcrr_found: false,
            game: None,
            libs: &l,
            heap: &Heap::Needed,
            hw: &hw,
            drive: None,
            power: &power,
            last_adapter: None,
            options: &bad_options,
            xess_chosen: false,
        });
        assert!(!checks.iter().any(|c| c.id == "battery" || c.id == "dgpu"));
        let find = |id| checks.iter().find(|c| c.id == id).unwrap();
        assert_eq!(find("vcrr").level, "bad");
        assert_eq!((find("dlss").level, find("dlss").fix), ("bad", "libs"));
        assert_eq!(find("streamline").level, "warn");
        assert_eq!(find("fsr").level, "ok");
        assert_eq!((find("heap").level, find("heap").fix), ("bad", "heap"));
        assert_eq!((find("ram").level, find("ram").fix), ("warn", "ram"));
        assert_eq!(find("driver").level, "warn");
        assert_eq!(find("options").fix, "options");
    }

    #[test]
    fn fsr_matters_on_other_cards() {
        let hw = Hardware { gpu: "AMD Radeon RX 7800 XT".into(), nvidia: false, framegen: false, driver_major: None, vram_gb: 16.0, ..rig() };
        let l = libs(&["fsr", "dlss"]);
        let power = Power::default();
        let checks = all(&Seen { vcrr_found: true, game: None, libs: &l, heap: &Heap::NotNvidia, hw: &hw, drive: None, power: &power, last_adapter: Some("AMD Radeon RX 7800 XT"), options: &[], xess_chosen: false });
        let find = |id| checks.iter().find(|c| c.id == id).map(|c| c.level);
        assert_eq!((find("fsr"), find("dlss"), find("streamline"), find("heap")), (Some("bad"), Some("warn"), None, None));
        assert_eq!(find("dgpu"), Some("ok"));
    }

    #[test]
    fn fsr_matters_on_gtx_cards() {
        let hw = Hardware { gpu: "NVIDIA GeForce GTX 1650".into(), nvidia: true, gtx: true, framegen: false, vram_gb: 3.9, ..rig() };
        let l = libs(&["fsr", "dlss"]);
        let power = Power::default();
        let checks = all(&Seen { vcrr_found: true, game: None, libs: &l, heap: &Heap::Set, hw: &hw, drive: None, power: &power, last_adapter: Some("NVIDIA GeForce GTX 1650"), options: &[], xess_chosen: false });
        let find = |id| checks.iter().find(|c| c.id == id).map(|c| c.level);
        assert_eq!((find("fsr"), find("dlss"), find("streamline")), (Some("bad"), Some("warn"), None));
    }
}
