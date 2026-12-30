//! Compiles our own HLSL (`shaders/replace`, `shaders/native`) for the programs we wrote ourselves, so that a player's PC needs no compiler.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[path = "dxc_path.rs"]
#[allow(dead_code, reason = "upstream's own build uses all of it")]
mod dxc_path;

// The replacements the classic version ships no more, each with its reason: `RETIRED`.
include!("retired_shaders.rs");
// Additional replacements retired only for the native pack (isolated out of Classic's `retired_shaders.rs`).
const NATIVE_RETIRED: &[&str] = &["7e39ed4b99383eeb.pixel"];

fn dxc() -> PathBuf {
    let named = std::env::var_os("DXC").filter(|d| !d.is_empty());
    if let Some(named) = named.as_ref().filter(|n| !dxc_path::is_bare(n)) {
        return named.into();
    }
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let newest = std::fs::read_dir(kits).into_iter().flatten().flatten().map(|v| v.path().join(r"x64\dxc.exe")).filter(|p| p.is_file()).max();
    if let (None, Some(kit)) = (&named, newest) {
        return kit;
    }
    let name = named.unwrap_or_else(|| "dxc".into());
    let (path, ext) = (std::env::var_os("PATH").unwrap_or_default(), std::env::var("PATHEXT").unwrap_or_default());
    dxc_path::on_path(&name, &path, Some(ext.as_str()), Path::is_file).unwrap_or_else(|| name.into())
}

/// The files beside a program that say what it binds (`shaders/replace/README.md`).
const BESIDE: [&str; 6] = ["views", "interface", "cbvs", "srvs", "tsrvs", "tuavs"];

/// The programs of folder `of`: `<16 hex digits>.<stage>`, and the source.
fn sources(of: &Path) -> Vec<(String, PathBuf)> {
    let mut all: Vec<_> = std::fs::read_dir(of)
        .unwrap_or_else(|e| panic!("{}: {e}", of.display()))
        .flatten()
        .filter_map(|e| Some((e.file_name().to_str()?.strip_suffix(".hlsl")?.to_owned(), e.path())))
        .collect();
    all.sort();
    all
}

fn profile(name: &str) -> &'static str {
    match name.split_once('.').filter(|(hash, _)| hash.len() == 16 && u64::from_str_radix(hash, 16).is_ok()) {
        Some((_, "compute")) => "cs_6_6",
        Some((_, "pixel")) => "ps_6_6",
        Some((_, "vertex")) => "vs_6_6",
        Some((_, "mesh")) => "ms_6_6",
        _ => panic!("{name}.hlsl: not named <16 hex digits>.<stage>.hlsl"),
    }
}

fn main() {
    // (Asked at run time: with one target folder for several checkouts `env!` may name another of them.)
    let shaders = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("../../shaders");
    let (root, native_replace, native) = (shaders.join("replace"), shaders.join("native-replace"), shaders.join("native"));
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let dxc = dxc();
    println!("cargo:rerun-if-changed={}", root.display());
    println!("cargo:rerun-if-changed={}", native_replace.display());
    println!("cargo:rerun-if-changed={}", native.display());
    println!("cargo:rerun-if-changed=retired_shaders.rs");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=no_rays.hlsli");
    println!("cargo:rerun-if-env-changed=DXC");
    // Overlay `shaders/native-replace` over Classic's untouched `shaders/replace`.
    let mut merged = std::collections::BTreeMap::new();
    for (name, path) in sources(&root) {
        merged.insert(name, path);
    }
    if native_replace.is_dir() {
        for (name, path) in sources(&native_replace) {
            merged.insert(name, path);
        }
    }
    let (mut usual, mut raw, mut native) = (merged.into_iter().collect::<Vec<_>>(), sources(&root.join("raw")), sources(&native));
    // Only mesh programs with a declared pack interface provide forms 83/84.
    // Sources that already ship as verified form-0 native_overrides in vcrr-pc are excluded here.
    let native_overrides = shaders.join("../crates/vcrr-pc/shaders/native_overrides");
    println!("cargo:rerun-if-changed={}", native_overrides.display());
    native.retain(|(name, path)| {
        name.ends_with(".mesh")
            && !native_overrides.join(format!("{name}.dxil")).is_file()
            && std::fs::read_to_string(path).expect("a native source").lines().any(|l| l.starts_with("// BINDS: "))
    });
    // (The list is of `shaders/replace`: a program of the other folder may stand for the same one of the game's.)
    [&mut usual, &mut raw].into_iter().for_each(|all| all.retain(|(name, _)| !RETIRED.contains(&&**name) && !NATIVE_RETIRED.contains(&&**name)));
    // (Those with a version for values two to a dword: `shaders/replace/packed_halves.hlsli`.)
    let halves = |from: &Path| std::fs::read_to_string(from).expect("a source").contains("#ifdef PACKED_HALVES");
    let packed: Vec<_> = usual.iter().filter(|(_, from)| halves(from)).collect();
    // Where each goes, its source and what it is built with.
    let mut jobs: Vec<(PathBuf, &str, &Path, &str)> = usual.iter().map(|(name, from)| (out.join(format!("{name}.dxil")), &**name, &**from, "")).collect();
    // upstream f45d664 (GPL-3.0-or-later). Build a second version of every ray program for non-DXR devices.
    let traces = |name: &str| [&native_replace, &root].iter().any(|dir| dir.join(format!("{name}.views")).is_file());
    jobs.extend(usual.iter().filter(|(name, _)| traces(name)).map(|(name, from)| (out.join(format!("{name}.no-rays.dxil")), &**name, &**from, "NO_RAYS")));
    jobs.extend(raw.iter().map(|(name, from)| (out.join(format!("{name}.raw.dxil")), &**name, &**from, "")));
    jobs.extend(packed.iter().map(|(name, from)| (out.join(format!("{name}.packed.dxil")), &**name, &**from, "PACKED_HALVES=1")));
    for (name, from) in &native {
        jobs.push((out.join(format!("{name}.native.dxil")), name, from, ""));
        jobs.push((out.join(format!("{name}.native-packed.dxil")), name, from, "PACKED_HALVES=1"));
    }
    let (next, failed) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some((to, name, from, with)) = jobs.get(next.fetch_add(1, Relaxed)) {
                    // What the ray programs count for the classic version's log: nobody binds a place for that here.
                    let text = std::fs::read_to_string(from).expect("a source");
                    let counts = |l: &str| l.trim_start().starts_with("rt_counts.") || l.contains("rt_counts : register(u252");
                    let mut source = from.to_path_buf();
                    if *with == "NO_RAYS" || text.lines().any(counts) {
                        source = to.with_extension("hlsl");
                        let kept: String = text.lines().filter(|l| !counts(l)).map(|l| l.to_owned() + "\n").collect();
                        let kept = if *with == "NO_RAYS" { include_str!("no_rays.hlsli").to_owned() + "\n" + &kept } else { kept };
                        std::fs::write(&source, kept).expect("a source without its counts");
                    }
                    // (As `apps/vcrr/build.rs` compiles them.)
                    let run = Command::new(&dxc)
                        .args(["-nologo", "-T", profile(name), "-E", "main", "-HV", "2021", "-O3", "-Qstrip_reflect"])
                        // (The sun's shadow blocks written whole: `sun_block.hlsli`. The classic version is built without.)
                        .args(["-D", "VCRR_SUN_BLOCK=1"])
                        .args(if with.is_empty() { vec![] } else { vec!["-D", with] })
                        .arg("-I")
                        .arg(from.parent().expect("a folder"))
                        .arg("-I")
                        .arg(&native_replace)
                        .arg("-I")
                        .arg(&root)
                        .arg(&source)
                        .arg("-Fo")
                        .arg(to)
                        .output();
                    match run {
                        Ok(run) if run.status.success() => {}
                        Ok(run) => failed.lock().unwrap().push(format!("{name}: {}", String::from_utf8_lossy(&run.stderr))),
                        Err(e) => failed.lock().unwrap().push(format!("{}: {e}; name the compiler in DXC", dxc.display())),
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "our programs:\n{}", failed.join("\n"));
    let mut list = String::from("pub(crate) static OURS: &[Ours] = &[\n");
    for (name, _) in &usual {
        let (hash, stage) = name.split_once('.').expect("two parts");
        let code = out.join(format!("{name}.dxil"));
        list += &format!("Ours {{ hash: 0x{hash}, stage: {stage:?}, code: include_bytes!({code:?})");
        if traces(name) {
            list += &format!(", no_rays: Some(include_bytes!({:?}))", out.join(format!("{name}.no-rays.dxil")));
        } else {
            list += ", no_rays: None";
        }
        for kind in BESIDE {
            // Overlay each binding file independently, just like the source.
            let file = format!("{name}.{kind}");
            let at = native_replace.join(&file);
            let at = if at.is_file() { at } else { root.join(file) };
            let text = if at.is_file() { format!("Some(include_str!({at:?}))") } else { "None".to_owned() };
            list += &format!(", {kind}: {text}");
        }
        list += " },\n";
    }
    list += "];\npub(crate) static PACKED: &[(u64, &[u8])] = &[\n";
    for (name, _) in &packed {
        let hash = name.strip_suffix(".pixel").expect("a packed version is of a pixel program");
        list += &format!("(0x{hash}, include_bytes!({:?})),\n", out.join(format!("{name}.packed.dxil")));
    }
    list += "];\npub(crate) static RAW: &[(u64, &[u8])] = &[\n";
    for (name, _) in &raw {
        let hash = name.strip_suffix(".compute").expect("a raw version is of a compute program");
        list += &format!("(0x{hash}, include_bytes!({:?})),\n", out.join(format!("{name}.raw.dxil")));
    }
    list += "];\npub(crate) static NATIVE: &[Native] = &[\n";
    for (name, from) in &native {
        let (hash, stage) = name.split_once('.').expect("two parts");
        let text = std::fs::read_to_string(from).expect("a source");
        let binds = text.lines().find_map(|l| l.strip_prefix("// BINDS: ")).map(str::trim).unwrap_or_else(|| panic!("{name}.hlsl: no line `// BINDS: <digest>`"));
        list += &format!("Native {{ hash: 0x{hash}, stage: {stage:?}, binds: {binds:?}, code: include_bytes!({:?}), packed: include_bytes!({:?}) }},\n", out.join(format!("{name}.native.dxil")), out.join(format!("{name}.native-packed.dxil")));
    }
    list += "];\n";
    std::fs::write(out.join("ours.rs"), list).expect("the list of our programs");
}
