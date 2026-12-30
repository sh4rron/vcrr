//! Where NVIDIA's files for DLSS are looked for, which the player has: this program brings none.
//!
//! In this order: the folder `VCRR_DLSS_PATH` names, `dlss` beside the program or one level up, the program's own folder,
//! then `VCRR_STREAMLINE_DIR` and `streamline` beside the program or one level up, and the folder `upstream get-dlss` fills, once every
//! file of that is there (upstream's `fetched.rs`, GPL-3.0-or-later). NGX gets the folders in the order they are to count.
//!
//! Frame Warp's library may lie in a folder of its own, as in VCRR: `VCRR_LATEWARP_PATH` names it or the file, else `reflex2` beside the program, or
//! where NVIDIA's own programs leave it.
//!
//! The library for neural rendering goes about in two kinds with one name: NVIDIA's own, and the one of upstream's releases, which nobody signed and
//! which NGX refuses. So a folder with one that is not signed goes behind the others where one of those has a signed one.
use std::path::{Path, PathBuf};

pub(super) const NEURAL: &str = "nvngx_dlssnr.dll";
const DLSS: &str = "nvngx_dlss.dll";
const RAYS: &str = "nvngx_dlssd.dll";
/// Frame generation's, which VCRR's launcher keeps in a folder of its own.
const BETWEEN: &str = "nvngx_dlssg.dll";
pub(super) const LATE: &str = "nvngx_latewarp.dll";
/// Where NVIDIA's programs leave it, some folders further down.
const LATE_LEFT: &str = r"C:\ProgramData\NVIDIA\NGX\models\latewarp";
/// What `upstream get-dlss` fetches: only with all of them did it come to its end.
const FETCHED: [&str; 8] =
    ["sl.interposer.dll", "sl.common.dll", "sl.dlss.dll", "sl.dlss_g.dll", "sl.reflex.dll", "sl.pcl.dll", "nvngx_dlss.dll", "nvngx_dlssg.dll"];

/// The folders there are, in the order they count.
pub(super) fn folders() -> Vec<PathBuf> {
    let of = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let program = std::env::current_exe().ok().and_then(|exe| exe.parent().map(PathBuf::from));
    let home = of("VCRR_HOME");
    let late = crate::mods::beside("reflex2");
    let all = in_order(there(of("VCRR_DLSS_PATH"), of("VCRR_STREAMLINE_DIR"), program, home), signed);
    with_late(all, of("VCRR_LATEWARP_PATH"), late, Path::new(LATE_LEFT))
}

/// Those for DLSS, and one with Frame Warp's library besides if they have none, or the player names one.
fn with_late(mut all: Vec<PathBuf>, named: Option<PathBuf>, beside: Option<PathBuf>, left: &Path) -> Vec<PathBuf> {
    let has = |folder: &PathBuf| folder.join(LATE).is_file();
    let named = named.map(|p| if p.is_file() { p.parent().map(PathBuf::from).unwrap_or_default() } else { p }).filter(has);
    if let Some(named) = named {
        // (One with DLSS in it does not go before the others: DLSS would come from there too.)
        let first = !named.join(DLSS).is_file();
        all.retain(|f| *f != named);
        all.insert(if first { 0 } else { all.len() }, named);
    } else if !all.iter().any(has) {
        all.extend(beside.filter(has).or_else(|| below(left, 4)));
    }
    all
}

/// The folder with Frame Warp's library in or below this one.
fn below(folder: &Path, deep: u32) -> Option<PathBuf> {
    if folder.join(LATE).is_file() {
        return Some(folder.into());
    }
    let all = std::fs::read_dir(folder).ok().filter(|_| deep > 1)?;
    all.flatten().map(|e| e.path()).filter(|p| p.is_dir()).find_map(|p| below(&p, deep - 1))
}

fn there(named: Option<PathBuf>, streamline: Option<PathBuf>, program: Option<PathBuf>, home: Option<PathBuf>) -> Vec<PathBuf> {
    let has = |folder: &PathBuf, file: &str| folder.join(file).is_file();
    // The launcher keeps the models beside native/, one level above native/vcrr-game.exe.
    let near = [program.as_deref(), program.as_deref().and_then(Path::parent)];
    let [dlss, above] = near.map(|p| p.map(|p| p.join("dlss")));
    let [beside, parent] = near.map(|p| p.map(|p| p.join("streamline")));
    let model = |p: &PathBuf| has(p, DLSS) || has(p, RAYS);
    let streams = [streamline, beside, parent].into_iter().flatten().filter(|p| has(p, BETWEEN) || model(p));
    let program = program.filter(|p| has(p, NEURAL) || model(p));
    let fetched = home.map(|h| h.join("nvidia-sdk").join("Streamline").join("bin").join("x64")).filter(|f| FETCHED.iter().all(|file| has(f, file)));
    let mut all: Vec<PathBuf> = Vec::new();
    for folder in [named, dlss, above, program].into_iter().flatten().chain(streams).chain(fetched).filter(|f| f.is_dir()) {
        if !all.contains(&folder) {
            all.push(folder);
        }
    }
    all
}

/// Those with a library for neural rendering that is not signed go last, if there is a signed one. (To look takes a while, so only where there is a choice.)
fn in_order(all: Vec<PathBuf>, signed: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let with: Vec<_> = all.iter().map(|f| f.join(NEURAL)).filter(|f| f.is_file()).collect();
    if with.len() < 2 || signed(&with[0]) {
        return all;
    }
    let not: Vec<_> = with.iter().filter(|f| !signed(f)).filter_map(|f| f.parent()).collect();
    if not.len() == with.len() {
        return all;
    }
    let (last, first): (Vec<_>, Vec<_>) = all.iter().cloned().partition(|f| not.contains(&f.as_path()));
    first.into_iter().chain(last).collect()
}

/// Whether Windows finds the file signed by somebody it trusts, and unchanged since.
pub(super) fn signed(file: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Security::WinTrust::*;
    let path: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    let mut info = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: path.as_ptr(),
        hFile: std::ptr::null_mut(),
        pgKnownSubject: std::ptr::null_mut(),
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut info },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // SAFETY: filled descriptions that live through both calls; the second gives back what the first one opened.
    unsafe {
        let said = WinVerifyTrust(std::ptr::null_mut(), &mut action, (&raw mut data).cast());
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(std::ptr::null_mut(), &mut action, (&raw mut data).cast());
        said == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(folder: &Path, files: &[&str]) {
        std::fs::create_dir_all(folder).unwrap();
        files.iter().for_each(|f| std::fs::write(folder.join(f), b"x").unwrap());
    }

    #[test]
    fn native_finds_the_launchers_models_without_overrides() {
        let root = std::env::temp_dir().join(format!("vcrr-native-models-{}", std::process::id()));
        let [program, dlss, stream] = ["native", "dlss", "streamline"].map(|f| root.join(f));
        let all = || there(None, None, Some(program.clone()), None);
        put(&program, &[]);
        put(&dlss, &[DLSS, RAYS]);
        put(&stream, &["sl.interposer.dll"]);
        assert_eq!(all(), [dlss.clone()]);
        put(&stream, &[BETWEEN]);
        assert_eq!(all(), [dlss.clone(), stream.clone()]);
        let (local, beside) = (program.join("dlss"), program.join("streamline"));
        put(&local, &[DLSS]);
        put(&beside, &[BETWEEN]);
        assert_eq!(all(), [local.clone(), dlss.clone(), beside.clone(), stream.clone()]);
        assert_eq!(there(Some(dlss.clone()), Some(stream.clone()), Some(program), None), [dlss, local, stream, beside]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn streamline_can_supply_dlss_without_frame_generation() {
        let root = std::env::temp_dir().join(format!("vcrr-stream-models-{}", std::process::id()));
        let program = root.join("native");
        let stream = root.join("streamline");
        put(&program, &[RAYS]);
        put(&stream, &[DLSS]);
        assert_eq!(there(None, Some(root.join("missing")), Some(program.clone()), None), [program, stream]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn frame_warps_library_may_have_a_folder_of_its_own() {
        let root = std::env::temp_dir().join(format!("vcrr-late-{}", std::process::id()));
        let [dlss, named, beside, left] = ["dlss", "named", "reflex2", "left"].map(|f| root.join(f));
        let all = |named: Option<PathBuf>| with_late(vec![dlss.clone()], named, Some(beside.clone()), &left);
        put(&dlss, &["nvngx_dlss.dll"]);
        assert_eq!(all(Some(named.clone())), [dlss.clone()], "a folder without it");
        let deep = left.join("versions").join("1").join("files");
        put(&deep, &[LATE]);
        assert_eq!(all(None), [dlss.clone(), deep]);
        put(&beside, &[LATE]);
        assert_eq!(all(None), [dlss.clone(), beside.clone()]);
        put(&named, &[LATE]);
        assert_eq!(all(Some(named.join(LATE))), [named.clone(), dlss.clone()]);
        put(&named, &["nvngx_dlss.dll"]);
        assert_eq!(all(Some(named.clone())), [dlss.clone(), named.clone()]);
        put(&dlss, &[LATE]);
        assert_eq!(all(None), [dlss.clone()]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_players_folders_count_and_a_signed_library_goes_first() {
        let root = std::env::temp_dir().join(format!("vcrr-nvidia-{}", std::process::id()));
        let (program, home) = (root.join("program"), root.join("home"));
        let (dlss, fetched) = (program.join("dlss"), home.join(r"nvidia-sdk\Streamline\bin\x64"));
        let all = || there(None, None, Some(program.clone()), Some(home.clone()));
        put(&program, &[]);
        put(&dlss, &["nvngx_dlss.dll"]);
        // Half a fetch is none.
        put(&fetched, &["sl.interposer.dll", NEURAL]);
        assert_eq!(all(), [dlss.clone()]);
        put(&fetched, &FETCHED);
        assert_eq!(all(), [dlss.clone(), fetched.clone()]);
        put(&program, &[NEURAL]);
        assert_eq!(all(), [dlss.clone(), program.clone(), fetched.clone()]);
        assert_eq!(there(Some(dlss.clone()), None, Some(program.clone()), None), [dlss.clone(), program.clone()]);
        let (beside, elsewhere) = (program.join("streamline"), root.join("elsewhere"));
        put(&beside, &["sl.interposer.dll"]);
        put(&elsewhere, &[BETWEEN]);
        assert!(!all().contains(&beside));
        assert_eq!(there(None, Some(elsewhere.clone()), Some(program.clone()), None), [dlss.clone(), program.clone(), elsewhere]);
        put(&beside, &[BETWEEN]);
        assert_eq!(all(), [dlss.clone(), program.clone(), beside.clone(), fetched.clone()]);
        std::fs::remove_dir_all(&beside).unwrap();
        // The one beside the program is not signed, the fetched one is.
        assert_eq!(in_order(all(), |f| f.starts_with(&home)), [dlss.clone(), fetched.clone(), program.clone()]);
        assert_eq!(in_order(all(), |_| false), all());
        assert_eq!(in_order(all(), |_| true), all());
        assert!(!signed(&program.join(NEURAL)));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
