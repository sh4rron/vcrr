//! The title's own `settings.ini` (`<data>\<title id>\settings.ini`), the file the menu over the
//! game (F10) shows and writes: the upscaler, its mode, frame generation, texture detail. The
//! launcher writes a preset's lines into it, as `vcrr recommend --apply` does, and leaves every
//! other line and comment as it is; whatever is changed later in F10 stays.

use std::path::{Path, PathBuf};

/// The title id `MicrosoftGame.config` in the game folder names (`<TitleId>7952987A</TitleId>`),
/// as eight hex digits.
pub fn title_id(game_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(game_dir.join("MicrosoftGame.config")).ok()?;
    id_in_manifest(&text)
}

pub fn id_in_manifest(text: &str) -> Option<String> {
    let start = text.find("<TitleId>")? + "<TitleId>".len();
    let end = start + text[start..].find("</TitleId>")?;
    let id = text[start..end].trim().trim_start_matches("0x").trim_start_matches("0X");
    let n = u32::from_str_radix(id, 16).ok().filter(|&n| n != 0)?;
    Some(format!("{n:08X}"))
}

/// `<data>\<id>\settings.ini`.
pub fn settings_ini(data: &Path, id: &str) -> PathBuf {
    data.join(id).join("settings.ini")
}

/// The value of `key` (any section), if the file has one.
pub fn get(ini: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(ini).ok()?;
    text.lines().find_map(|l| {
        let (k, v) = l.trim().split_once('=')?;
        (!l.trim_start().starts_with([';', '#']) && k.trim().eq_ignore_ascii_case(key))
            .then(|| v.split([';', '#']).next().unwrap_or_default().trim().to_string())
    })
}

/// Sets each `key = value` of `lines`: in place where the file has the key, else at the end of
/// `[section]` (made when the file has none). Every other line is kept.
pub fn set(ini: &Path, section: &str, lines: &[(&str, &str)]) -> std::io::Result<()> {
    let old = std::fs::read_to_string(ini).unwrap_or_default();
    let mut out: Vec<String> = old.lines().map(str::to_string).collect();
    for (key, value) in lines {
        let new = format!("{key} = {value}");
        let at = out.iter().position(|l| {
            let t = l.trim_start();
            !t.starts_with([';', '#']) && t.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
        });
        if let Some(i) = at {
            out[i] = new;
            continue;
        }
        let head = format!("[{section}]");
        match out.iter().position(|l| l.trim().eq_ignore_ascii_case(&head)) {
            Some(h) => {
                // After the section's last line before the next section.
                let end = out[h + 1..].iter().position(|l| l.trim_start().starts_with('[')).map_or(out.len(), |n| h + 1 + n);
                let mut at = end;
                while at > h + 1 && out[at - 1].trim().is_empty() {
                    at -= 1;
                }
                out.insert(at, new);
            }
            None => {
                if out.last().is_some_and(|l| !l.trim().is_empty()) {
                    out.push(String::new());
                }
                out.push(head);
                out.push(new);
            }
        }
    }
    if let Some(dir) = ini.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = ini.with_extension("ini.tmp");
    let mut text = out.join("\r\n");
    text.push_str("\r\n");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, ini)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_id_of_a_manifest() {
        assert_eq!(id_in_manifest("<Game><TitleId>7952987A</TitleId></Game>").as_deref(), Some("7952987A"));
        assert_eq!(id_in_manifest("<TitleId> 1a2b </TitleId>").as_deref(), Some("00001A2B"));
        assert_eq!(id_in_manifest("<Game/>"), None);
        assert_eq!(id_in_manifest("<TitleId>0</TitleId>"), None);
    }

    #[test]
    fn sets_keys_in_place_or_in_their_section() {
        let d = tempfile::tempdir().unwrap();
        let ini = d.path().join("T").join("settings.ini");
        set(&ini, "picture", &[("upscaler", "dlss")]).unwrap();
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), "[picture]\r\nupscaler = dlss\r\n");
        std::fs::write(&ini, "; c\n[picture]\n; Upscaler.\nupscaler = default\n\n[other]\nx = 1\n").unwrap();
        set(&ini, "picture", &[("upscaler", "fsr"), ("upscaler_mode", "quality")]).unwrap();
        let text = std::fs::read_to_string(&ini).unwrap();
        assert_eq!(text, "; c\r\n[picture]\r\n; Upscaler.\r\nupscaler = fsr\r\nupscaler_mode = quality\r\n\r\n[other]\r\nx = 1\r\n");
        assert_eq!(get(&ini, "upscaler_mode").as_deref(), Some("quality"));
        assert_eq!(get(&ini, "missing"), None);
    }
}
