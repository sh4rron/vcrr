//! Bug report: the launcher's and the game's newest logs and a short summary of the PC, with personal
//! paths taken out, packed in one .zip the user can attach to an issue.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// Replaces what would say who the user is: `C:\Users\<name>` (any drive, either slash, any
/// case) becomes `C:\Users\USER`, and the user name and the computer's name on their own become
/// `USER` and `PC`. Each `(text, replacement)` in `also` is replaced first (the game folder).
pub fn scrub(text: &str, user: Option<&str>, computer: Option<&str>, also: &[(String, String)]) -> String {
    let mut out = text.to_string();
    for (from, to) in also {
        if !from.is_empty() {
            out = replace_ci(&out, from, to);
            out = replace_ci(&out, &from.replace('\\', "/"), &to.replace('\\', "/"));
        }
    }
    out = scrub_users(&out);
    for (name, with) in [(user, "USER"), (computer, "PC")] {
        if let Some(name) = name.filter(|n| n.len() >= 3) {
            out = replace_ci(&out, name, with);
        }
    }
    out
}

/// `\Users\<anything up to the next slash or quote>` -> `\Users\USER`.
fn scrub_users(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(at) = lower[i..].find("users").map(|a| a + i) {
        let before = at.checked_sub(1).map(|b| text.as_bytes()[b]);
        let after = text.as_bytes().get(at + 5).copied();
        if matches!(before, Some(b'\\' | b'/')) && matches!(after, Some(b'\\' | b'/')) {
            out.push_str(&text[i..at + 6]);
            let rest = &text[at + 6..];
            let end = rest.find(['\\', '/', '"', '\'', '\n', '\r', ';', '\0']).unwrap_or(rest.len());
            if end > 0 {
                out.push_str("USER");
            }
            i = at + 6 + end;
        } else {
            out.push_str(&text[i..at + 5]);
            i = at + 5;
        }
    }
    out.push_str(&text[i..]);
    out
}

fn replace_ci(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return text.to_string();
    }
    let lower = text.to_lowercase();
    let needle = from.to_lowercase();
    // Lower-casing can change lengths outside ASCII; fall back to exact matching then.
    if lower.len() != text.len() {
        return text.replace(from, to);
    }
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(at) = lower[i..].find(&needle).map(|a| a + i) {
        out.push_str(&text[i..at]);
        out.push_str(to);
        i = at + needle.len();
    }
    out.push_str(&text[i..]);
    out
}

/// Writes the scrubbed files into a fresh folder and packs it as `zip` with Windows' own
/// `tar.exe` (bsdtar, which writes .zip by the name's extension).
pub fn pack(files: &[(String, String)], staging: &Path, zip: &Path) -> Result<PathBuf> {
    let _ = std::fs::remove_dir_all(staging);
    std::fs::create_dir_all(staging).with_context(|| format!("creating {}", staging.display()))?;
    for (name, text) in files {
        std::fs::write(staging.join(name), text)?;
    }
    let _ = std::fs::remove_file(zip);
    let mut tar = std::process::Command::new("tar.exe");
    tar.arg("-a").arg("-c").arg("-f").arg(zip).arg("-C").arg(staging);
    for (name, _) in files {
        tar.arg(name);
    }
    crate::run::hide_window(&mut tar);
    let status = tar.status().context("running tar.exe")?;
    anyhow::ensure!(status.success() && zip.is_file(), "tar.exe could not write {}", zip.display());
    let _ = std::fs::remove_dir_all(staging);
    Ok(zip.to_path_buf())
}

/// The end of a long text, at most `bytes` of it, from a line start.
pub fn tail(text: &str, bytes: usize) -> &str {
    if text.len() <= bytes {
        return text;
    }
    let mut start = text.len() - bytes;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let from = text[start..].find('\n').map_or(start, |n| start + n + 1);
    &text[from..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_out_personal_paths() {
        let text = r#"log C:\Users\Jane Doe\AppData\Local\vcrr\logs\a.log and c:/users/jane doe/x; game D:\Games\My Copy\game.exe on JANE-PC by Jane Doe"#;
        let got = scrub(
            text,
            Some("Jane Doe"),
            Some("JANE-PC"),
            &[(r"D:\Games\My Copy".into(), r"<GAME>".into())],
        );
        assert_eq!(
            got,
            r#"log C:\Users\USER\AppData\Local\vcrr\logs\a.log and c:/users/USER/x; game <GAME>\game.exe on PC by USER"#
        );
    }

    #[test]
    fn leaves_other_users_words() {
        assert_eq!(scrub("the users said", None, None, &[]), "the users said");
        assert_eq!(scrub(r"C:\Users\", None, None, &[]), r"C:\Users\");
    }

    #[test]
    fn tails_at_a_line() {
        assert_eq!(tail("one\ntwo\nthree\n", 8), "three\n");
        assert_eq!(tail("short", 100), "short");
    }
}
