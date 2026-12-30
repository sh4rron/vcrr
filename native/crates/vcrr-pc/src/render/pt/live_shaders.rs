//! Optional live DXIL replacement. Keep old programs alive through their submission fences.
use super::{gpu, reuse};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};
use windows::Win32::Graphics::Direct3D12::ID3D12Device;
static WRITER: Mutex<()> = Mutex::new(());
static GEN: AtomicU64 = AtomicU64::new(0);
static SEQUENCE: AtomicU64 = AtomicU64::new(0);
#[derive(Default)]
struct Overrides {
    pt: BTreeMap<&'static str, Arc<gpu::Pass>>,
}
static OVERRIDES: RwLock<Overrides> = RwLock::new(Overrides { pt: BTreeMap::new() });
pub(super) fn select(name: &str) -> Option<Arc<gpu::Pass>> {
    if GEN.load(Ordering::Acquire) == 0 {
        return None;
    }
    OVERRIDES
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .pt
        .get(name)
        .cloned()
}
#[derive(Default)]
pub struct ReloadReport {
    pub generation: u64,
    pub reloaded: Vec<(&'static str, String, f64)>,
    pub errors: Vec<(&'static str, String)>,
}
pub fn clear() -> ReloadReport {
    let _writer = WRITER.lock().unwrap_or_else(|error| error.into_inner());
    if GEN.load(Ordering::Acquire) != 0 {
        let mut overrides = OVERRIDES.write().unwrap_or_else(|error| error.into_inner());
        *overrides = Overrides::default();
        GEN.store(0, Ordering::Release);
    }
    ReloadReport::default()
}

pub fn reload_from_dir(dir: &Path) -> ReloadReport {
    match crate::render::hooks::pt_renderer().filter(|_| super::owns_indirect()) {
        Some(host) => reload(&host.device, dir),
        None => ReloadReport {
            generation: GEN.load(Ordering::Acquire),
            errors: vec![("device", "host D3D12 device is not ready".into())],
            ..Default::default()
        },
    }
}

fn container_root(code: &[u8]) -> Option<&[u8]> {
    let word =
        |offset: usize| Some(u32::from_le_bytes(code.get(offset..offset.checked_add(4)?)?.try_into().ok()?) as usize);
    if !code.starts_with(b"DXBC") || word(24)? != code.len() {
        return None;
    }
    let count = word(28)?;
    let table = code.get(32..32usize.checked_add(count.checked_mul(4)?)?)?;
    for row in table.chunks_exact(4) {
        let offset = u32::from_le_bytes(row.try_into().ok()?) as usize;
        let start = offset.checked_add(8)?;
        let part = code.get(offset..start)?;
        if &part[..4] == b"RTS0" {
            return code.get(start..start.checked_add(word(offset + 4)?)?);
        }
    }
    None
}

fn compile_pt(device: &ID3D12Device, code: &[u8], builtin: &[u8]) -> Result<gpu::Pass, String> {
    if !code.starts_with(b"DXBC") || !code.get(4..20).is_some_and(|hash| hash.iter().any(|&byte| byte != 0)) {
        return Err("expected a signed DXIL container".into());
    }
    let root = container_root(code).ok_or("missing embedded root signature")?;
    if Some(root) != container_root(builtin) {
        return Err("root signature differs from the recording ABI".into());
    }
    gpu::make_pass(device, code).map_err(|error| error.to_string())
}

fn reload(device: &ID3D12Device, dir: &Path) -> ReloadReport {
    let _writer = WRITER.lock().unwrap_or_else(|error| error.into_inner());
    let mut report = ReloadReport {
        generation: GEN.load(Ordering::Acquire),
        ..Default::default()
    };
    let mut staged = Overrides::default();
    for (name, builtin) in gpu::LIVE_SHADERS.into_iter().chain(reuse::live_shaders()) {
        if let Some(pass) = load(dir, name, "dxil", &mut report, |code| compile_pt(device, code, builtin)) {
            staged.pt.insert(name, Arc::new(pass));
        }
    }
    if !report.reloaded.is_empty() {
        let mut overrides = OVERRIDES.write().unwrap_or_else(|error| error.into_inner());
        overrides.pt.extend(staged.pt);
        report.generation = SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1;
        GEN.store(report.generation, Ordering::Release);
    } else if report.errors.is_empty() {
        report
            .errors
            .push(("directory", format!("no supported shader files in {}", dir.display())));
    }
    report
}

fn load<T>(
    dir: &Path,
    name: &'static str,
    extension: &str,
    report: &mut ReloadReport,
    build: impl FnOnce(&[u8]) -> Result<T, String>,
) -> Option<T> {
    let path = dir.join(format!("{name}.{extension}"));
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => {
            report.errors.push((name, error.to_string()));
            return None;
        }
    };
    let started = Instant::now();
    match build(&bytes) {
        Ok(pass) => {
            let hash = blake3::hash(&bytes).to_hex().to_string();
            report
                .reloaded
                .push((name, hash[..8].into(), started.elapsed().as_secs_f64() * 1_000.0));
            Some(pass)
        }
        Err(error) => {
            report.errors.push((name, error));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_shader_containers_require_the_matching_root() {
        for (name, code) in gpu::LIVE_SHADERS.into_iter().chain(reuse::live_shaders()) {
            assert!(container_root(code).is_some(), "{name}");
            assert!(container_root(&code[..code.len() - 1]).is_none());
        }
        assert_ne!(container_root(gpu::SHADERS[0].1), container_root(gpu::SHADERS[1].1));
        assert_eq!(container_root(gpu::SHADERS[1].1), container_root(gpu::SHADERS[2].1));
        assert!(container_root(b"DXBC").is_none());
    }
}
