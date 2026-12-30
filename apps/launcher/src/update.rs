//! Updates from the repository's GitHub Releases: a check at start (nothing is downloaded then),
//! the download and install only when the player clicks. The package's SHA-256 is compared with
//! the one the release publishes (its `.sha256` file, else a line of its notes) before anything is
//! unpacked, and nothing is installed without one. What it replaces is kept for a rollback; the
//! player's own files (`options.ini`, `data\`, `cache\`, `logs\`, `launcher-data\`) are never
//! touched. Windows' own `curl.exe` and `tar.exe` do the fetching and unpacking.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::Digest;

pub const REPO: &str = "sh4rron/vcrr";

/// What an update never replaces in the package folder.
const KEEP: [&str; 6] = ["options.ini", "data", "cache", "logs", "launcher-data", "controls.ini"];

/// The release this build is: `v` and the workspace's version.
pub fn current() -> String {
    format!("v{}", env!("CARGO_PKG_VERSION"))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Release {
    pub tag: String,
    pub name: String,
    /// The first lines of the release notes.
    pub notes: String,
    pub zip_url: Option<String>,
    pub zip_name: Option<String>,
    /// Package size in bytes as reported by GitHub Releases, if present.
    #[serde(default)]
    pub zip_size: Option<u64>,
    /// The SHA-256 the notes give for the zip, if they do.
    pub sha256: Option<String>,
    /// The release's `<zip>.sha256` file, if it has one.
    pub sha256_url: Option<String>,
    pub page: String,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Progress {
    /// One of `"download"`, `"verify"`, `"unpack"`, `"install"`.
    pub phase: &'static str,
    pub done: u64,
    pub total: u64,
    pub pct: u8,
}

pub fn download_pct(done: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    ((done.saturating_mul(100)) / total).min(99) as u8
}

/// Tags like `v0.2.1` or `v2026.11.30.01` compare as their number groups.
pub fn newer(tag: &str, than: &str) -> bool {
    let nums = |t: &str| -> Vec<u64> { t.trim_start_matches('v').split(['.', '-']).filter_map(|p| p.parse().ok()).collect() };
    !nums(tag).is_empty() && nums(tag) > nums(than)
}

fn curl(args: &[&str]) -> Result<Vec<u8>> {
    let mut cmd = std::process::Command::new("curl.exe");
    cmd.args(["-fsSL", "--max-time", "600", "-H", "User-Agent: vcrr-launcher"]).args(args);
    crate::run::hide_window(&mut cmd);
    let out = cmd.output().context("running curl.exe")?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(out.stdout)
}

pub fn latest() -> Result<Release> {
    let body = curl(&[
        "--max-time",
        "20",
        "-H",
        "Accept: application/vnd.github+json",
        &format!("https://api.github.com/repos/{REPO}/releases/latest"),
    ])?;
    parse_release(&serde_json::from_slice(&body)?)
}

/// How many published releases are newer than `current` ("you are N versions behind"): drafts
/// and pre-releases do not count.
pub fn count_newer(releases: &serde_json::Value, current: &str) -> u32 {
    releases.as_array().map_or(0, |list| {
        list.iter()
            .filter(|r| !r.get("draft").and_then(|d| d.as_bool()).unwrap_or(false))
            .filter(|r| !r.get("prerelease").and_then(|d| d.as_bool()).unwrap_or(false))
            .filter_map(|r| r.get("tag_name").and_then(|t| t.as_str()))
            .filter(|tag| newer(tag, current))
            .count() as u32
    })
}

/// [`count_newer`] over the repository's last 30 releases.
pub fn behind(current: &str) -> Result<u32> {
    let body = curl(&[
        "--max-time",
        "20",
        "-H",
        "Accept: application/vnd.github+json",
        &format!("https://api.github.com/repos/{REPO}/releases?per_page=30"),
    ])?;
    Ok(count_newer(&serde_json::from_slice(&body)?, current))
}

pub fn parse_release(v: &serde_json::Value) -> Result<Release> {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    let tag = s("tag_name");
    if tag.is_empty() {
        bail!("no tag in the release");
    }
    let notes_full = s("body");
    let assets: Vec<&serde_json::Value> = v.get("assets").and_then(|a| a.as_array()).map(|a| a.iter().collect()).unwrap_or_default();
    let name_of = |a: &serde_json::Value| a.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string();
    let url_of = |a: &serde_json::Value| a.get("browser_download_url").and_then(|n| n.as_str()).map(str::to_string);
    // The package: a .zip named vcrr; the FULL one (with the libraries) before others.
    let mut zips: Vec<&&serde_json::Value> = assets
        .iter()
        .filter(|a| {
            let n = name_of(a).to_ascii_lowercase();
            n.ends_with(".zip") && n.contains("vcrr")
        })
        .collect();
    zips.sort_by_key(|a| !name_of(a).to_ascii_lowercase().contains("full"));
    let asset = zips.first().copied();
    let zip_name = asset.map(|a| name_of(a));
    let zip_size = asset.and_then(|a| a.get("size").and_then(|n| n.as_u64()));
    let sha256 = zip_name.as_deref().and_then(|n| sha_for(&notes_full, n));
    let sha256_url = zip_name.as_deref().and_then(|zip| {
        let want = format!("{zip}.sha256").to_ascii_lowercase();
        assets.iter().find(|a| name_of(a).to_ascii_lowercase() == want).and_then(|a| url_of(a))
    });
    let notes: Vec<&str> = notes_full.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).take(6).collect();
    Ok(Release {
        name: s("name"),
        notes: notes.join("\n"),
        zip_url: asset.and_then(|a| url_of(a)),
        zip_name,
        zip_size,
        sha256,
        sha256_url,
        page: s("html_url"),
        tag,
    })
}

/// A 64-hex-digit word on a line that names `file` (or the only such word of a `.sha256` file).
pub fn sha_for(text: &str, file: &str) -> Option<String> {
    let word = |l: &str| l.split(|c: char| !c.is_ascii_hexdigit()).find(|w| w.len() == 64).map(str::to_ascii_lowercase);
    text.lines().filter(|l| l.contains(file)).find_map(word)
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut hasher = sha2::Sha256::new();
    let mut f = std::fs::File::open(path)?;
    std::io::copy(&mut f, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn curl_download_with_progress(url: &str, dest: &Path, total: u64, on_progress: &mut impl FnMut(Progress)) -> Result<()> {
    use std::io::Read;
    use std::process::Stdio;
    let dest_text = dest.to_string_lossy().into_owned();
    let mut cmd = std::process::Command::new("curl.exe");
    cmd.args(["-fsSL", "--max-time", "600", "-H", "User-Agent: vcrr-launcher", "-o", &dest_text, url])
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    crate::run::hide_window(&mut cmd);
    let mut child = cmd.spawn().context("running curl.exe")?;
    let mut last_done = u64::MAX;
    loop {
        let done = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
        if done != last_done {
            last_done = done;
            on_progress(Progress { phase: "download", done, total, pct: download_pct(done, total) });
        }
        if let Some(status) = child.try_wait().context("waiting for curl.exe")? {
            if !status.success() {
                let mut err = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    let _ = stderr.read_to_string(&mut err);
                }
                bail!("{}", err.trim());
            }
            let final_done = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(total);
            on_progress(Progress { phase: "download", done: final_done, total: total.max(final_done), pct: 100 });
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

/// Downloads the package, checks its SHA-256, unpacks it and puts its files in place in `here`
/// (the files it replaces go to `data\rollback\<current>`). The launcher is then started again.
#[allow(dead_code)]
pub fn install(release: &Release, here: &Path, data: &Path) -> Result<()> {
    install_with_progress(release, here, data, |_| {})
}

pub fn install_with_progress(
    release: &Release,
    here: &Path,
    data: &Path,
    mut on_progress: impl FnMut(Progress),
) -> Result<()> {
    let url = release.zip_url.as_deref().context("the release has no package .zip")?;
    let zip_name = release.zip_name.clone().unwrap_or_else(|| "package.zip".into());
    let total = release.zip_size.unwrap_or(0);
    on_progress(Progress { phase: "download", done: 0, total, pct: 0 });
    let want = match (&release.sha256, &release.sha256_url) {
        (Some(h), _) => h.clone(),
        (None, Some(u)) => {
            let text = String::from_utf8_lossy(&curl(&[u])?).into_owned();
            sha_for(&text, &zip_name)
                .or_else(|| text.split(|c: char| !c.is_ascii_hexdigit()).find(|w| w.len() == 64).map(str::to_ascii_lowercase))
                .context("the release's .sha256 file has no SHA-256")?
        }
        (None, None) => bail!("the release publishes no SHA-256 for {zip_name}: not installed"),
    };
    let dir = data.join("update");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let zip = dir.join("release.zip");
    curl_download_with_progress(url, &zip, total, &mut on_progress)?;
    let final_size = std::fs::metadata(&zip).map(|m| m.len()).unwrap_or(total);
    on_progress(Progress { phase: "verify", done: final_size, total: total.max(final_size), pct: 100 });
    let got = sha256_file(&zip)?;
    if got != want {
        bail!("the download's SHA-256 is {got}, the release says {want}: not installed");
    }
    on_progress(Progress { phase: "unpack", done: final_size, total: total.max(final_size), pct: 100 });
    let unpacked = dir.join("files");
    std::fs::create_dir_all(&unpacked)?;
    let mut tar = std::process::Command::new("tar.exe");
    tar.arg("-x").arg("-f").arg(&zip).arg("-C").arg(&unpacked);
    crate::run::hide_window(&mut tar);
    if !tar.status()?.success() {
        bail!("tar.exe could not unpack the download");
    }
    let root = package_root(&unpacked).context("the download has no bin\\vcrr.exe")?;
    on_progress(Progress { phase: "install", done: final_size, total: total.max(final_size), pct: 100 });
    let backup = data.join("rollback").join(current());
    let _ = std::fs::remove_dir_all(&backup);
    std::fs::create_dir_all(&backup)?;
    swap_in(&root, here, &backup)?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// The folder of an unpacked package: the one with `bin\vcrr.exe`, at the top or one below.
fn package_root(unpacked: &Path) -> Option<PathBuf> {
    if unpacked.join("bin").join("vcrr.exe").is_file() {
        return Some(unpacked.to_path_buf());
    }
    std::fs::read_dir(unpacked).ok()?.filter_map(|e| Some(e.ok()?.path())).find(|p| p.join("bin").join("vcrr.exe").is_file())
}

/// Each file below `from` goes to the same place below `to`; a file it replaces moves to the same
/// place below `backup` first (a running program can be renamed on Windows, though not
/// overwritten). The player's own files and folders ([`KEEP`]) at the top are left alone.
fn swap_in(from: &Path, to: &Path, backup: &Path) -> Result<()> {
    swap_dir(from, to, backup, true)
}

fn swap_dir(from: &Path, to: &Path, backup: &Path, top: bool) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if top && KEEP.iter().any(|k| name.to_string_lossy().eq_ignore_ascii_case(k)) {
            continue;
        }
        let target = to.join(&name);
        if entry.file_type()?.is_dir() {
            swap_dir(&entry.path(), &target, &backup.join(&name), false)?;
            continue;
        }
        if target.exists() {
            std::fs::create_dir_all(backup)?;
            std::fs::rename(&target, backup.join(&name)).with_context(|| format!("moving {} aside", target.display()))?;
        }
        std::fs::copy(entry.path(), &target).with_context(|| format!("writing {}", target.display()))?;
    }
    Ok(())
}

/// The releases kept for a rollback, newest first.
pub fn rollbacks(data: &Path) -> Vec<String> {
    let mut tags: Vec<String> = std::fs::read_dir(data.join("rollback"))
        .map(|d| d.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect())
        .unwrap_or_default();
    tags.sort_by(|a, b| if newer(a, b) { std::cmp::Ordering::Less } else if newer(b, a) { std::cmp::Ordering::Greater } else { b.cmp(a) });
    tags
}

/// Puts a kept release back; the files it replaces are kept as `current()` in turn.
pub fn rollback(tag: &str, here: &Path, data: &Path) -> Result<()> {
    anyhow::ensure!(!tag.contains(['/', '\\']) && tag != ".." && tag != ".", "bad release name");
    let from = data.join("rollback").join(tag);
    anyhow::ensure!(from.is_dir(), "nothing kept for {tag}");
    let staging = data.join("rollback-staging");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::rename(&from, &staging)?;
    let backup = data.join("rollback").join(current());
    let _ = std::fs::remove_dir_all(&backup);
    std::fs::create_dir_all(&backup)?;
    swap_in(&staging, here, &backup)?;
    let _ = std::fs::remove_dir_all(&staging);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_compare_as_numbers() {
        assert!(newer("v0.2.2", "v0.2.1"));
        assert!(newer("v0.10.0", "v0.9.9"));
        assert!(!newer("v0.2.1", "v0.2.1"));
        assert!(!newer("v0.2", "v0.2.1"));
        assert!(newer("v0.2.1", "dev"));
    }

    #[test]
    fn reads_a_release() {
        let hash = "ab".repeat(32);
        let v = serde_json::json!({
            "tag_name": "v0.2.2",
            "name": "VCRR v0.2.2",
            "html_url": "https://github.com/x/y/releases/tag/v0.2.2",
            "body": format!("## What's new\n- Fewer stutters\n- Faster first start\n\nSHA-256\n{hash}  vcrr-v0.2.2-windows-nvidia-FULL.zip\n"),
            "assets": [
                {"name": "vcrr-v0.2.2-windows-nvidia.zip", "browser_download_url": "https://a/slim.zip"},
                {"name": "vcrr-v0.2.2-windows-nvidia-FULL.zip", "size": 218188765, "browser_download_url": "https://a/full.zip"},
                {"name": "vcrr-v0.2.2-windows-nvidia-FULL.zip.sha256", "browser_download_url": "https://a/full.zip.sha256"}
            ]
        });
        let r = parse_release(&v).unwrap();
        assert_eq!(r.tag, "v0.2.2");
        assert_eq!(r.zip_url.as_deref(), Some("https://a/full.zip"));
        assert_eq!(r.zip_size, Some(218_188_765));
        assert_eq!(download_pct(0, 0), 0);
        assert_eq!(download_pct(100, 200), 50);
        assert_eq!(download_pct(200, 200), 99);
        assert_eq!(r.sha256_url.as_deref(), Some("https://a/full.zip.sha256"));
        assert_eq!(r.sha256, Some(hash));
        assert!(r.notes.starts_with("- Fewer stutters"));
    }

    #[test]
    fn swaps_files_keeps_the_old_ones_and_the_players_own() {
        let d = tempfile::tempdir().unwrap();
        let (new, app, keep) = (d.path().join("new"), d.path().join("app"), d.path().join("keep"));
        for p in [new.join("bin"), app.join("bin"), new.join("data"), app.join("data")] {
            std::fs::create_dir_all(p).unwrap();
        }
        std::fs::write(new.join("bin").join("vcrr.exe"), "2").unwrap();
        std::fs::write(app.join("bin").join("vcrr.exe"), "1").unwrap();
        std::fs::write(new.join("options.ini"), "new").unwrap();
        std::fs::write(app.join("options.ini"), "mine").unwrap();
        std::fs::write(new.join("data").join("x"), "new").unwrap();
        swap_in(&new, &app, &keep).unwrap();
        assert_eq!(std::fs::read_to_string(app.join("bin").join("vcrr.exe")).unwrap(), "2");
        assert_eq!(std::fs::read_to_string(keep.join("bin").join("vcrr.exe")).unwrap(), "1");
        assert_eq!(std::fs::read_to_string(app.join("options.ini")).unwrap(), "mine");
        assert!(!app.join("data").join("x").exists());
        assert_eq!(package_root(&d.path().join("new")), Some(new.clone()));
    }

    #[test]
    fn rollbacks_newest_first() {
        let d = tempfile::tempdir().unwrap();
        for t in ["v0.2.0", "v0.10.0", "v0.9.1"] {
            std::fs::create_dir_all(d.path().join("rollback").join(t)).unwrap();
        }
        assert_eq!(rollbacks(d.path()), vec!["v0.10.0", "v0.9.1", "v0.2.0"]);
        assert!(rollback("..", d.path(), d.path()).is_err());
    }
}

#[cfg(test)]
mod behind_tests {
    #[test]
    fn versions_behind_counts_published_newer_releases_only() {
        let list = serde_json::json!([
            { "tag_name": "v0.4.0-rc1", "prerelease": true, "draft": false },
            { "tag_name": "v0.3.2", "prerelease": false, "draft": true },
            { "tag_name": "v0.3.2", "prerelease": false, "draft": false },
            { "tag_name": "v0.3.1", "prerelease": false, "draft": false },
            { "tag_name": "v0.3.0", "prerelease": false, "draft": false },
            { "tag_name": "v0.2.1", "prerelease": false, "draft": false },
        ]);
        assert_eq!(super::count_newer(&list, "v0.3.0"), 2);
        assert_eq!(super::count_newer(&list, "v0.3.2"), 0);
        assert_eq!(super::count_newer(&serde_json::json!({ "message": "rate limited" }), "v0.3.0"), 0);
    }
}
