//! DLSS 5 neural rendering over DLSS's upscaled picture (experimental, `VCRR_DLSS5=1`, which the
//! launcher's DLSS 5 switch sets). It runs from `nvngx_dlssnr.dll` in `bin\dlss5`: NVIDIA's own signed file on RTX 50
//! cards, one known file on RTX 40 cards ([`direct`]). A missing file, a card or a driver without it turns it off
//! for the run with a warning, and DLSS goes on as without it.

mod direct;
mod range;

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

use crate::dlss::{Map, Ngx, Params, result_text, succeeded};
use crate::host::HostList;

const DLL: &str = "nvngx_dlssnr.dll";
/// NGX's number of the feature (`NVSDK_NGX_Feature_Reserved18`).
const FEATURE: i32 = 18;
/// Model preset B, and the model's third look: the most natural of each.
const PRESET: i32 = 2;
const STYLE: i32 = 2;
/// How much of the model's picture is taken: low, so that faces and lighting stay the title's.
const STRENGTHS: [(&std::ffi::CStr, f32); 4] = [
    (c"DLSSNR.Intensity", 0.09),
    (c"DLSSNR.LocalStructureStrength", 0.26),
    (c"DLSSNR.LocalToneStrength", 0.16),
    (c"DLSSNR.SkinStructureStrength", 0.18),
];

/// Whether DLSS 5 was asked for at the start.
pub fn wanted() -> bool {
    static ASKED: OnceLock<bool> = OnceLock::new();
    *ASKED.get_or_init(|| std::env::var("VCRR_DLSS5").is_ok_and(|v| v.trim() == "1"))
}

fn dir_in(bin: &Path) -> Option<PathBuf> {
    let dir = bin.join("dlss5");
    dir.join(DLL).is_file().then_some(dir)
}

/// Where the model runs: NVIDIA's signed one through NGX on RTX 50 cards, the known file on its own on RTX 40.
enum Model {
    Ngx(PathBuf),
    Direct(direct::Checked),
}

/// The model in `bin\dlss5`, checked once; none without DLSS 5 asked for, or with a file that is refused.
fn model() -> Option<&'static Model> {
    static MODEL: OnceLock<Option<Model>> = OnceLock::new();
    if !wanted() {
        return None;
    }
    MODEL
        .get_or_init(|| {
            let found = (|| {
                let bin = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_owned));
                let dir = bin.and_then(|b| dir_in(&b)).ok_or_else(|| format!("{DLL} is not in bin\\dlss5"))?;
                let file = dir.join(DLL);
                match crate::mfg::arch() {
                    crate::mfg::Arch::Blackwell => crate::slfg::verify_signature(&file)
                        .map(|()| Model::Ngx(dir))
                        .map_err(|why| format!("{DLL} is not NVIDIA's signed file: {why}")),
                    crate::mfg::Arch::Ada => direct::check(&file).map(Model::Direct),
                    _ => Err("it needs an RTX 40 or 50 card".to_owned()),
                }
            })();
            found.map_err(give_up).ok()
        })
        .as_ref()
}

/// The folder for NGX to search: that of NVIDIA's signed model only.
pub(crate) fn ngx_dir() -> Option<&'static PathBuf> {
    match model()? {
        Model::Ngx(dir) => Some(dir),
        Model::Direct(_) => None,
    }
}

pub(crate) fn on() -> bool {
    wanted() && GIVEN_UP.get().is_none()
}

static GIVEN_UP: OnceLock<String> = OnceLock::new();

fn give_up(why: String) {
    if GIVEN_UP.set(why.clone()).is_ok() {
        tracing::warn!("DLSS 5 neural rendering: off for this run: {why}");
    }
}

static RUNS: AtomicU64 = AtomicU64::new(0);

struct Feature {
    /// The library's own functions where it runs without NGX ([`direct`]).
    direct: Option<&'static direct::Calls>,
    handle: usize,
    params: usize,
    output: [u32; 2],
}

impl Drop for Feature {
    fn drop(&mut self) {
        let Some(ngx) = crate::dlss::ngx() else { return };
        let _held = crate::dlss::lock();
        // SAFETY: handle and params came from NGX and no in-flight list references them.
        unsafe {
            match self.direct {
                Some(calls) => direct::as_core(|| (calls.release)(self.handle as *mut c_void)),
                None => (ngx.release)(self.handle as *mut c_void),
            };
            (ngx.destroy)(self.params as *mut Params);
        }
    }
}

static MADE: Mutex<Option<Arc<Feature>>> = Mutex::new(None);
static RANGE: Mutex<Option<Arc<range::Range>>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Capabilities {
    available: Option<i32>,
    needs_newer_driver: Option<i32>,
    init_result: Option<i32>,
}

fn query_capabilities(ngx: &Ngx) -> Capabilities {
    let mut caps = std::ptr::null_mut();
    // SAFETY: NGX capability export writes the allocated parameter map pointer.
    if !succeeded(unsafe { (ngx.capability)(&mut caps) }) || caps.is_null() {
        return Capabilities::default();
    }
    let map = Map { params: caps, layout: ngx.layout };
    let info = Capabilities {
        available: map.get_i32(c"DLSSNR.Available"),
        needs_newer_driver: map.get_i32(c"DLSSNR.NeedsUpdatedDriver"),
        init_result: map.get_i32(c"DLSSNR.FeatureInitResult"),
    };
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        let init_hex = info.init_result.map(|v| result_text(v as u32));
        tracing::info!(
            available = ?info.available,
            needs_newer_driver = ?info.needs_newer_driver,
            init_result = ?info.init_result,
            init_result_text = ?init_hex,
            "DLSS 5 neural rendering: NGX capability report"
        );
    }
    // SAFETY: capability map owned by caller.
    unsafe { (ngx.destroy)(caps) };
    info
}

const NEW_DRIVER: &str = "NVIDIA driver update required for DLSS 5 neural rendering";

fn needs_driver(caps: Capabilities) -> bool {
    caps.needs_newer_driver.is_some_and(|v| v != 0)
}

fn capability_block_reason(caps: Capabilities) -> Option<String> {
    if needs_driver(caps) {
        return Some(NEW_DRIVER.to_owned());
    }
    if caps.available == Some(0) {
        let detail = caps.init_result.map_or_else(
            || "none".to_owned(),
            |code| format!("{code} / {}", result_text(code as u32)),
        );
        return Some(format!(
            "NGX reports DLSS 5 neural rendering unavailable on this card or driver (init_result={detail}); it needs an RTX 50 card"
        ));
    }
    if caps.available.is_none() {
        return Some("NGX does not report DLSS 5 neural rendering on this card or driver; it needs an RTX 50 card".to_owned());
    }
    None
}

fn make(ngx: &Ngx, host: &crate::host::Host, model: &Model, list: *mut c_void, output: [u32; 2]) -> Option<Feature> {
    let caps = query_capabilities(ngx);
    let direct = match model {
        Model::Ngx(_) => capability_block_reason(caps).map_or(Ok(None), Err),
        Model::Direct(_) if needs_driver(caps) => Err(NEW_DRIVER.to_owned()),
        Model::Direct(file) => direct::calls(file, ngx, host).map(Some),
    };
    let direct = match direct {
        Ok(direct) => direct,
        Err(why) => {
            give_up(why);
            return None;
        }
    };
    let mut params = std::ptr::null_mut();
    // The library on its own takes a capability map, as its init did.
    let new_map = if direct.is_some() { ngx.capability } else { ngx.allocate };
    // SAFETY: NGX parameter map allocation under NGX lock.
    let result = unsafe { new_map(&mut params) };
    if !succeeded(result) || params.is_null() {
        give_up(format!("NGX parameter map allocation failed ({})", result_text(result)));
        return None;
    }
    let map = Map { params, layout: ngx.layout };
    map.set_u32(c"CreationNodeMask", 1);
    map.set_u32(c"VisibilityNodeMask", 1);
    map.set_u32(c"Width", output[0]);
    map.set_u32(c"Height", output[1]);
    map.set_u32(c"DLSSNR.Width", output[0]);
    map.set_u32(c"DLSSNR.Height", output[1]);
    map.set_i32(c"DLSSNR.Hint.Render.Preset", PRESET);
    map.set_i32(c"FreeMemOnReleaseFeature", 1);
    let mut handle = std::ptr::null_mut();
    // SAFETY: open host list, valid parameter map, and out pointer under NGX lock.
    let result = match direct {
        Some(calls) => direct::as_core(|| unsafe { (calls.create)(list, FEATURE, params, &mut handle) }),
        // SAFETY: as above.
        None => unsafe { (ngx.create)(list, FEATURE, params, &mut handle) },
    };
    if succeeded(result) && !handle.is_null() {
        tracing::info!(output = format_args!("{}x{}", output[0], output[1]), "DLSS 5 neural rendering: feature created");
        return Some(Feature { direct, handle: handle as usize, params: params as usize, output });
    }
    // SAFETY: parameter map from `allocate`.
    unsafe { (ngx.destroy)(params) };
    give_up(format!("NGX refused the feature ({})", result_text(result)));
    None
}

/// The passes around the model for pictures of `size`; a set for another size goes once `list` is done.
fn range_for(device: &ID3D12Device, list: &HostList, size: [u32; 2]) -> Option<Arc<range::Range>> {
    let mut slot = RANGE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(range) = slot.as_ref().filter(|r| r.fits(size)) {
        return Some(range.clone());
    }
    match range::Range::new(device, size) {
        Ok(range) => {
            let range = Arc::new(range);
            if let Some(old) = slot.replace(range.clone()) {
                list.hold(Box::new(old));
            }
            Some(range)
        }
        Err(why) => {
            give_up(format!("its passes were not made ({}x{}: {why})", size[0], size[1]));
            None
        }
    }
}

pub(crate) struct Frame {
    pub output: *mut c_void,
    pub depth: *mut c_void,
    pub vectors: *mut c_void,
    pub render: [u32; 2],
    pub upscale: [u32; 2],
    pub vectors_scale: [f32; 2],
    pub jitter: [f32; 2],
    pub reset: bool,
    pub depth_inverted: bool,
}

pub(crate) fn record(list: &HostList, state: &mut crate::draw::State, ngx: &Ngx, frame: &Frame) {
    if !wanted() || GIVEN_UP.get().is_some() {
        return;
    }
    let Some(model) = model() else { return };
    if frame.output.is_null()
        || frame.depth.is_null()
        || frame.vectors.is_null()
        || frame.render[0] == 0
        || frame.render[1] == 0
    {
        return;
    }
    let Some(host) = crate::host::host() else { return };
    // SAFETY: device health query.
    if unsafe { host.device.GetDeviceRemovedReason() }.is_err() {
        return;
    }
    // SAFETY: host texture of the title's output, alive through this call.
    let Some(output) = (unsafe { ID3D12Resource::from_raw_borrowed(&frame.output) }) else { return };
    // SAFETY: live D3D12 resource.
    let desc = unsafe { output.GetDesc() };
    let size = [desc.Width as u32, desc.Height];
    if size[0] == 0 || size[1] == 0 {
        return;
    }
    let raw = list.list.as_raw();
    let cached = MADE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .filter(|f| f.output == size)
        .cloned();
    let feature = if let Some(f) = cached {
        f
    } else {
        let made = {
            let _held = crate::dlss::lock();
            list.foreign(|| make(ngx, host, model, raw, size))
        };
        state.after_foreign(list);
        let Some(made) = made else { return };
        let made = Arc::new(made);
        let old = MADE.lock().unwrap_or_else(|e| e.into_inner()).replace(made.clone());
        if let Some(old) = old {
            list.hold(Box::new(old));
        }
        made
    };
    let Some(range) = range_for(&host.device, list, size) else { return };
    crate::cardzones::own(list, "layer: DLSS 5 neural rendering");
    range.encode(&host.device, list, output, frame.reset);
    let map = Map { params: feature.params as *mut Params, layout: ngx.layout };
    let result = {
        let _held = crate::dlss::lock();
        map.set_resource(c"DLSSNR.Color", range.input());
        map.set_resource(c"DLSSNR.Output", range.output());
        map.set_resource(c"DLSSNR.MVec", frame.vectors);
        map.set_resource(c"DLSSNR.Depth", frame.depth);
        for (name, [x, y, w, h]) in [
            ("Color", [0, 0, size[0], size[1]]),
            ("Output", [0, 0, size[0], size[1]]),
            ("MVec", [0, 0, frame.render[0], frame.render[1]]),
            ("Depth", [0, 0, frame.render[0], frame.render[1]]),
        ] {
            let key = |part: &str| {
                std::ffi::CString::new(format!("DLSSNR.{name}Subrect{part}")).unwrap_or_default()
            };
            map.set_u32(&key("BaseX"), x);
            map.set_u32(&key("BaseY"), y);
            map.set_u32(&key("Width"), w);
            map.set_u32(&key("Height"), h);
        }
        let scale = |v: f32| if v == 0.0 { 1.0 } else { v };
        map.set_f32(c"DLSSNR.MVecScaleX", scale(frame.vectors_scale[0]));
        map.set_f32(c"DLSSNR.MVecScaleY", scale(frame.vectors_scale[1]));
        map.set_f32(c"Jitter.Offset.X", frame.jitter[0]);
        map.set_f32(c"Jitter.Offset.Y", frame.jitter[1]);
        map.set_i32(c"DLSSNR.Reset", i32::from(frame.reset));
        map.set_i32(c"DLSSNR.DepthInverted", i32::from(frame.depth_inverted));
        map.set_i32(c"DLSSNR.Enabled", 1);
        for (name, value) in STRENGTHS {
            map.set_f32(name, value);
        }
        map.set_i32(c"DLSSNR.Style", STYLE);
        map.set_i32(c"DLSSNR.UseAutoMask", 1);
        // SAFETY: open host list, live feature, and parameter map under NGX lock.
        list.foreign(|| unsafe {
            let handle = feature.handle as *const c_void;
            match feature.direct {
                Some(calls) => direct::as_core(|| (calls.evaluate)(raw, handle, map.params, std::ptr::null())),
                None => (ngx.evaluate)(raw, handle, map.params, std::ptr::null()),
            }
        })
    };
    range.decode(&host.device, list, output, succeeded(result));
    list.hold(Box::new(range));
    list.hold(Box::new(feature));
    state.after_foreign(list);
    if succeeded(result) {
        let n = RUNS.fetch_add(1, Relaxed);
        if n == 0 {
            tracing::info!(
                output = format_args!("{}x{}", size[0], size[1]),
                upscale = format_args!("{}x{}", frame.upscale[0], frame.upscale[1]),
                render = format_args!("{}x{}", frame.render[0], frame.render[1]),
                "DLSS 5 neural rendering: first frame evaluated"
            );
        }
    } else {
        give_up(format!("evaluation failed ({})", result_text(result)));
    }
}

/// Retires any cached DLSS 5 feature and its passes once in-flight
/// submissions finish (called when the last upscaler context is destroyed).
pub(crate) fn clear() {
    let old = MADE.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(old) = old {
        crate::host::retire(old);
    }
    let range = RANGE.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(range) = range {
        crate::host::retire(range);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_or_driver_without_it_is_told_apart() {
        let ok = Capabilities { available: Some(1), needs_newer_driver: Some(0), init_result: Some(1) };
        assert_eq!(capability_block_reason(ok), None);
        let old = Capabilities { needs_newer_driver: Some(1), ..ok };
        assert!(capability_block_reason(old).unwrap().contains("driver update"));
        for none in [Capabilities { available: Some(0), ..ok }, Capabilities::default()] {
            assert!(capability_block_reason(none).unwrap().contains("RTX 50"));
        }
    }

    #[test]
    fn the_model_is_looked_for_in_its_own_folder_only() {
        let bin = std::env::temp_dir().join(format!("vcrr-dlss5-{}", std::process::id()));
        std::fs::create_dir_all(bin.join("dlss5")).unwrap();
        std::fs::write(bin.join(DLL), b"x").unwrap();
        assert_eq!(dir_in(&bin), None);
        std::fs::write(bin.join("dlss5").join(DLL), b"x").unwrap();
        assert_eq!(dir_in(&bin), Some(bin.join("dlss5")));
        let _ = std::fs::remove_dir_all(&bin);
    }
}
