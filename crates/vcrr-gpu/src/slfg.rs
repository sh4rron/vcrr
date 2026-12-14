//! DLSS Frame Generation and Reflex through NVIDIA Streamline: the second
//! frame generation backend, ported from Darner (`darner-gpu::streamline`,
//! its Linux/NVIDIA fork "ultimate"), where it is the path that shows
//! generated frames under Proton.
//!
//! `VCRR_FG_BACKEND` picks the backend of DLSS frame generation:
//!
//! - `streamline` (opt-in, never the default): Streamline's `sl.interposer.dll`
//!   and its plugins (`sl.dlss_g.dll`, `sl.reflex.dll`, `sl.pcl.dll`,
//!   `sl.common.dll`, `nvngx_dlssg.dll`) are loaded from a folder
//!   ([`dir`]) when the host device is made; the direct queue is made through
//!   Streamline's device proxy and the swap chain through its DXGI factory
//!   proxy, so the swap chain is Streamline's and DLSS-G generates and paces
//!   the frames itself at each of our presents. Every present is tagged with
//!   the copies of the frame's depth and motion vectors that
//!   [`crate::dlssfg`] takes at the title's upscaler dispatch, and with
//!   constants made from the same camera. Reflex's sleep and PCL markers
//!   ([`crate::reflex`]) go through Streamline (DLSS-G needs them).
//! - `ngx` (the default, on Windows and under Wine alike): vcrr's own path, NGX's frame generation
//!   evaluated by the layer and paced by its own thread ([`crate::dlssfg`]).
//!
//! `VCRR_STREAMLINE_DIR` names the folder; without it the first of
//! `<exe>\streamline` and `<exe>\dlss` that
//! holds `sl.interposer.dll`. `VCRR_STREAMLINE_VERIFY=0` skips the
//! signature check of the interposer. `VCRR_STREAMLINE_LOG=<folder>`:
//! Streamline's own verbose log there. `VCRR_SL_BUFFERS` (2..8, default 2):
//! back buffers of the swap chain while Streamline owns it. Two, as NVIDIA's
//! own samples use: with four, generated and real frames went out in uneven
//! pairs (as VODKA found and undid in its 0.5.2).
//!
//! How many frames are generated follows the layer's frame generation
//! setting (its menu: 2x to 6x), within what DLSS-G says this card gives.
//! Anything missing leaves our plain present as it was, with a warning.
//!
//! With MFG Unlocker asked for (`VCRR_MFG_UNLOCKER`), `VCRR_FG_BACKEND` not
//! set and Streamline's files found ([`find_runtime`]), `vcrr run` picks
//! this backend itself ([`prefer`]): the unlocker lets DLSS frame generation
//! through only once Streamline has started (`slInit`, `slSetD3DDevice`),
//! and refuses every creation on the `ngx` path (`0xBAD00001`).
//!
//! Without `VCRR_FG_BACKEND=streamline` (or that pick) nothing of this module runs:
//! [`init`] is not called, nothing is loaded, and every hook in
//! `crate::host`, `crate::dlssfg` and `crate::reflex` sees it as off.

#![allow(clippy::not_unsafe_ptr_arg_deref)]

pub(crate) mod abi;

use std::ffi::{CStr, c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::Interface;

const INTERPOSER: &str = "sl.interposer.dll";
/// The project id NGX is given (engine "custom", no NVIDIA application id).
const PROJECT_ID: &CStr = c"4e1b7a3c-52d9-4f60-8c2e-91a7d3b5f04c";
const ENGINE_VERSION: &CStr = c"vcrr 0.1";
/// Frame generation wants viewport 0.
const VIEWPORT_FG: u32 = 0;
/// `D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE`: the state of rest of
/// the input copies of `crate::dlssfg`.
const INPUT_STATE: u32 = 0x40;
const _: () = assert!(
    windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE.0 == INPUT_STATE as i32
);

macro_rules! once {
    ($level:ident, $($arg:tt)*) => {{
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| tracing::$level!($($arg)*));
    }};
}

/// Whether DLSS frame generation goes through Streamline: only with
/// `VCRR_FG_BACKEND=streamline` (or `sl`), or when `vcrr run` picked it for
/// MFG Unlocker ([`prefer`]). Else vcrr's own NGX path, on Windows and
/// under Wine alike.
pub fn backend_streamline() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = asks_streamline(std::env::var_os("VCRR_FG_BACKEND").as_deref());
        if on {
            tracing::info!("frame generation: Streamline backend asked for (VCRR_FG_BACKEND=streamline)");
        }
        on || PREFERRED.load(Acquire)
    })
}

/// `VCRR_FG_BACKEND` names Streamline (`streamline` or `sl`), as
/// [`vcrr_core::switch::word`] reads it.
fn asks_streamline(value: Option<&std::ffi::OsStr>) -> bool {
    matches!(backend_word(value), Some("streamline" | "sl" | "skodar"))
}

/// `VCRR_FG_BACKEND` as [`vcrr_core::switch::word_in`] reads it.
fn backend_word(value: Option<&std::ffi::OsStr>) -> Option<&'static str> {
    let backends = ["ngx", "streamline", "sl", "skodar"];
    vcrr_core::switch::word_in("VCRR_FG_BACKEND", value, &backends)
}

/// `VCRR_FG_BACKEND=skodar`: the Streamline backend as SFL-Larp's Skodar
/// drives it (GPL-3.0, from the same Darner line): three back buffers in
/// Streamline's swap chain instead of two, more for 3x and up ([`buffers`]).
/// (The 3x refused on an RTX 4060 Laptop, `native_most=1`, was not the
/// buffers: Streamline had read DLSS-G's most before the unlocker patched
/// it; a 5060 ran 3x with two. See `crate::mfg::arm_early_unlock`.)
pub fn skodar() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| backend_word(std::env::var_os("VCRR_FG_BACKEND").as_deref()) == Some("skodar"))
}

/// [`prefer`] was called.
static PREFERRED: AtomicBool = AtomicBool::new(false);

/// Picks the Streamline backend without `VCRR_FG_BACKEND`: `vcrr run` does
/// when MFG Unlocker is asked for, the variable is not set and
/// [`find_runtime`] found Streamline (the unlocker lets DLSS frame
/// generation through only after Streamline's start). Call before the host
/// device is made; later it changes nothing.
pub fn prefer() {
    PREFERRED.store(true, Release);
}

struct Library(windows_sys::Win32::Foundation::HMODULE);

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: this owns the reference LoadLibraryExW took.
        unsafe { windows_sys::Win32::Foundation::FreeLibrary(self.0) };
    }
}

// SAFETY: a module handle.
unsafe impl Send for Library {}
// SAFETY: as above.
unsafe impl Sync for Library {}

struct Sl {
    _library: Library,
    init: abi::SlInit,
    is_feature_supported: abi::SlIsFeatureSupported,
    set_tag_for_frame: abi::SlSetTagForFrame,
    get_feature_requirements: abi::SlGetFeatureRequirements,
    get_feature_version: abi::SlGetFeatureVersion,
    upgrade_interface: abi::SlUpgradeInterface,
    set_constants: abi::SlSetConstants,
    get_native_interface: abi::SlGetNativeInterface,
    get_feature_function: abi::SlGetFeatureFunction,
    get_new_frame_token: abi::SlGetNewFrameToken,
    set_d3d_device: abi::SlSetD3DDevice,
}

static SL: OnceLock<Sl> = OnceLock::new();

#[derive(Default)]
struct Functions {
    dlssg_set_options: Option<abi::SlDlssgSetOptions>,
    dlssg_get_state: Option<abi::SlDlssgGetState>,
    reflex_set_options: Option<abi::SlReflexSetOptions>,
    reflex_sleep: Option<abi::SlReflexSleep>,
    pcl_set_marker: Option<abi::SlPclSetMarker>,
}

static FUNCTIONS: OnceLock<Functions> = OnceLock::new();
/// slInit said DLSS-G and Reflex are supported on this adapter.
static SUPPORTED: AtomicBool = AtomicBool::new(false);
/// The device was handed over and the functions found.
static FG_READY: AtomicBool = AtomicBool::new(false);
static REFLEX_READY: AtomicBool = AtomicBool::new(false);
/// Our swap chain is Streamline's proxy.
static SWAP_CHAIN_PROXIED: AtomicBool = AtomicBool::new(false);
/// Why Streamline is not in, for the menu's status.
static WHY_NOT: OnceLock<String> = OnceLock::new();
/// The card Streamline's support was checked on ([`default_adapter`]).
static CHECKED_ON: OnceLock<windows::Win32::Foundation::LUID> = OnceLock::new();

struct Proxies {
    _device: ID3D12Device,
    queue: ID3D12CommandQueue,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Proxies {}
// SAFETY: as above.
unsafe impl Sync for Proxies {}

static PROXIES: OnceLock<Proxies> = OnceLock::new();

/// Frame generation through Streamline can run: device and swap chain are
/// its proxies.
pub(crate) fn live() -> bool {
    FG_READY.load(Acquire) && SWAP_CHAIN_PROXIED.load(Acquire)
}

/// The device was handed to Streamline for frame generation (its swap chain
/// is made through it when the presenter is made).
pub(crate) fn ready() -> bool {
    FG_READY.load(Acquire)
}

/// Reflex goes through Streamline ([`crate::reflex`]).
pub(crate) fn reflex_ready() -> bool {
    REFLEX_READY.load(Acquire)
}

/// Back buffers of a swap chain Streamline owns, without `VCRR_SL_BUFFERS`.
const DEFAULT_BUFFERS: u32 = 2;

/// The same with Skodar ([`skodar`]), as the larp-framegen build gave
/// Streamline's swap chain.
const SKODAR_BUFFERS: u32 = 3;

/// The back buffers of a swap chain Streamline owns, fixed when it is
/// first made (the count `slDLSSGSetOptions` is told must stay its count).
pub(crate) fn buffers() -> u32 {
    static N: OnceLock<u32> = OnceLock::new();
    *N.get_or_init(|| {
        let default = default_buffers(skodar(), crate::dlssfg::asked_count());
        buffers_from(std::env::var("VCRR_SL_BUFFERS").ok().as_deref(), default)
    })
}

/// The back buffers without `VCRR_SL_BUFFERS`: two on the `streamline`
/// backend (its pacing as it was; a 5060 got 3x and 4x with two, so the
/// count does not gate them), and with Skodar three or, for more frames
/// generated to each than one (`asked`), [`buffers_for`] that.
fn default_buffers(skodar: bool, asked: u32) -> u32 {
    if skodar { SKODAR_BUFFERS.max(buffers_for(asked)) } else { DEFAULT_BUFFERS }
}

/// The back buffers for frame generation that shows up to `generated`
/// generated frames and the title's own for each of its frames: two where
/// it is one (2x) or none, else one more than the frames shown per frame
/// of the title (3x: 4, 4x: 5), so that presents at even steps do not wait
/// on a buffer the screen still holds. From SFL-Larp's `buffers_for`
/// (`larp-gpu/src/dlssfg.rs`, GPL-3.0).
fn buffers_for(generated: u32) -> u32 {
    if generated > 1 { generated.min(5) + 2 } else { 2 }
}

/// `VCRR_SL_BUFFERS` as [`buffers`] takes it: 2 to 8, else `default`.
fn buffers_from(value: Option<&str>, default: u32) -> u32 {
    value.and_then(|v| v.trim().parse::<u32>().ok()).filter(|n| (2..=8).contains(n)).unwrap_or(default)
}

/// The folder Streamline is loaded from: `VCRR_STREAMLINE_DIR`, else the
/// first of the usual places that holds the interposer.
pub fn dir() -> Option<PathBuf> {
    if let Some(v) = vcrr_core::config::env_path("VCRR_STREAMLINE_DIR") {
        return Some(v);
    }
    usual_dirs().into_iter().find(|d| d.join(INTERPOSER).is_file())
}

/// The usual places of Streamline's folder, in the order they are tried.
fn usual_dirs() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        candidates.push(exe_dir.join("streamline"));
        candidates.push(exe_dir.join("dlss"));
    }
    if let Some(dlss) = vcrr_core::config::env_path("VCRR_DLSS_PATH") {
        candidates.push(dlss);
    }
    candidates
}

/// What Streamline loads from its folder for frame generation, besides the
/// interposer: the plugins of the features [`init`] asks for.
const PLUGINS: [&str; 4] = ["sl.common.dll", "sl.dlss_g.dll", "sl.reflex.dll", "sl.pcl.dll"];

/// A file of Streamline's that is not there, and the folders it was looked
/// for in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingFile {
    pub file: &'static str,
    pub searched: Vec<PathBuf>,
}

/// The folder [`dir`] gives if the interposer and every plugin of frame
/// generation are in it, else the first file missing. Nothing is loaded or
/// verified here: [`init`] does both.
pub fn find_runtime() -> Result<PathBuf, MissingFile> {
    let Some(dir) = dir().filter(|d| d.join(INTERPOSER).is_file()) else {
        let searched = match vcrr_core::config::env_path("VCRR_STREAMLINE_DIR") {
            Some(v) => vec![v],
            None => usual_dirs(),
        };
        return Err(MissingFile { file: INTERPOSER, searched });
    };
    match PLUGINS.iter().find(|file| !dir.join(file).is_file()) {
        Some(&file) => Err(MissingFile { file, searched: vec![dir] }),
        None => Ok(dir),
    }
}

/// Loads Streamline and asks for DLSS-G, Reflex and PCL; call once, before
/// the host device is made, and only with [`backend_streamline`] (the
/// caller checks; this checks again). Fails soft: logged, and the plain
/// present stays.
pub(crate) fn init() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if !backend_streamline() {
            return;
        }
        match load_and_init() {
            Ok(()) => {}
            Err(why) => {
                tracing::warn!("Streamline frame generation (VCRR_FG_BACKEND=streamline): {why}; vcrr's own present stays");
                let _ = WHY_NOT.set(why);
            }
        }
    });
}

fn load_and_init() -> Result<(), String> {
    let dir = dir().ok_or_else(|| {
        format!("no {INTERPOSER} found (VCRR_STREAMLINE_DIR, <exe>\\streamline, <exe>\\dlss)")
    })?;
    let path = std::path::absolute(dir.join(INTERPOSER)).map_err(|e| e.to_string())?;
    if !path.is_file() {
        return Err(format!("no {INTERPOSER} in {}", dir.display()));
    }
    if std::env::var("VCRR_STREAMLINE_VERIFY").is_ok_and(|v| v.trim() == "0") {
        tracing::warn!("Streamline: the interposer's signature is not checked (VCRR_STREAMLINE_VERIFY=0)");
    } else {
        verify_signature(&path)?;
    }
    let loaded = load(&path)?;
    let _ = SL.set(loaded);
    let sl = SL.get().ok_or("Streamline was loaded twice")?;
    let dlss_dir = crate::dlss::model_folder().map(PathBuf::from).filter(|d| d.is_dir());
    let search_dirs = plugin_search_paths(&dir, dlss_dir.as_deref());
    let wide_dirs: Vec<Vec<u16>> = search_dirs.iter().map(|p| wide(p)).collect();
    let paths: Vec<*const u16> = wide_dirs.iter().map(|w| w.as_ptr()).collect();
    let log_dir = std::env::var_os("VCRR_STREAMLINE_LOG").filter(|v| !v.is_empty() && v != "0").map(PathBuf::from);
    let log_wide = log_dir.as_deref().map(wide);
    let features = [abi::FEATURE_DLSS_G, abi::FEATURE_REFLEX, abi::FEATURE_PCL];
    let preferences = abi::Preferences {
        base: abi::BaseStructure::new(abi::PREFERENCES, 1),
        show_console: false,
        log_level: if log_dir.is_some() { abi::LOG_VERBOSE } else { abi::LOG_DEFAULT },
        paths_to_plugins: paths.as_ptr(),
        num_paths_to_plugins: paths.len() as u32,
        path_to_logs_and_data: log_wide.as_ref().map_or(std::ptr::null(), |w| w.as_ptr()),
        allocate_callback: std::ptr::null(),
        release_callback: std::ptr::null(),
        log_message_callback: Some(log_message),
        // No downloads (OTA): only what is in the folder runs.
        flags: abi::DISABLE_CL_STATE_TRACKING
            | abi::DISABLE_DEBUG_TEXT
            | abi::USE_MANUAL_HOOKING
            | abi::USE_DXGI_FACTORY_PROXY
            | abi::USE_FRAME_BASED_RESOURCE_TAGGING,
        features_to_load: features.as_ptr(),
        num_features_to_load: features.len() as u32,
        application_id: 0,
        engine: abi::ENGINE_CUSTOM,
        engine_version: ENGINE_VERSION.as_ptr(),
        project_id: PROJECT_ID.as_ptr(),
        render_api: abi::RENDER_API_D3D12,
    };
    // SAFETY: a filled preferences structure; the library copies what it keeps.
    let code = unsafe { (sl.init)(&preferences, abi::SDK_VERSION) };
    if code != 0 {
        return Err(format!("slInit failed: {} ({code})", abi::result_name(code)));
    }
    let adapter = default_adapter();
    let luid = adapter.as_ref().map(|a| a.1);
    if let Some(luid) = luid {
        let _ = CHECKED_ON.set(luid);
    }
    let supported = |feature: u32, name: &str| -> bool {
        let Some(luid) = luid else { return false };
        let info = abi::AdapterInfo {
            base: abi::BaseStructure::new(abi::ADAPTER_INFO, 1),
            device_luid: std::ptr::from_ref(&luid).cast(),
            device_luid_size: size_of_val(&luid) as u32,
            vk_physical_device: std::ptr::null_mut(),
        };
        // SAFETY: an adapter description that lives through the call.
        let code = unsafe { (sl.is_feature_supported)(feature, &info) };
        let needs = requirements(sl, feature);
        if code == abi::RESULT_OK {
            tracing::info!(requirements = needs, "Streamline: {name} is supported on this GPU");
            true
        } else {
            tracing::warn!(requirements = needs, "Streamline: {name} is not supported here: {} ({code})", abi::result_name(code));
            false
        }
    };
    let framegen = supported(abi::FEATURE_DLSS_G, "DLSS Frame Generation");
    let reflex = supported(abi::FEATURE_REFLEX, "Reflex");
    tracing::info!(
        library = %path.display(),
        adapter = adapter.as_ref().map_or("?", |a| a.0.as_str()),
        framegen,
        reflex,
        "Streamline loaded (manual hooking, no downloads)"
    );
    if !(framegen && reflex) {
        return Err("DLSS Frame Generation or Reflex is not supported on this adapter (see above)".into());
    }
    SUPPORTED.store(true, Release);
    Ok(())
}

fn requirements(sl: &Sl, feature: u32) -> String {
    // SAFETY: plain data; pointers null, counts zero.
    let mut r: abi::FeatureRequirements = unsafe { std::mem::zeroed() };
    r.base = abi::BaseStructure::new(abi::FEATURE_REQUIREMENTS, 2);
    // SAFETY: a structure to fill.
    if unsafe { (sl.get_feature_requirements)(feature, &mut r) } != 0 {
        return "?".into();
    }
    format!(
        "OS {} (needs {}), driver {} (needs {}){}{}",
        r.os_version_detected,
        r.os_version_required,
        r.driver_version_detected,
        r.driver_version_required,
        if r.flags & abi::REQUIRES_HARDWARE_SCHEDULING != 0 { ", hardware GPU scheduling" } else { "" },
        if r.flags & abi::REQUIRES_VSYNC_OFF != 0 { ", v-sync off" } else { "" },
    )
}

/// The card the host device is made on first (`host::create_host_device`,
/// #852): the first hardware card of DXGI's high-performance order, else
/// DXGI's first card. On a hybrid laptop DXGI's first card is often the
/// integrated GPU, which Streamline was asked about before (#617).
fn default_adapter() -> Option<(String, windows::Win32::Foundation::LUID)> {
    // SAFETY: plain factory and adapter queries.
    unsafe {
        let mut listed = Vec::new();
        if let Ok(factory) = CreateDXGIFactory2::<IDXGIFactory6>(DXGI_CREATE_FACTORY_FLAGS(0)) {
            // As in create_host_device: the order ends at the first error.
            while let Ok(adapter) = factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                listed.len() as u32,
                DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
            ) {
                listed.push(adapter.GetDesc1().ok());
            }
        }
        let desc = match first_tried(&listed) {
            // A card without a description is tried there too; it has no
            // LUID to check here.
            Some(at) => listed[at]?,
            None => CreateDXGIFactory1::<IDXGIFactory1>()
                .ok()?
                .EnumAdapters1(0)
                .ok()?
                .GetDesc1()
                .ok()?,
        };
        let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
        Some((String::from_utf16_lossy(&desc.Description[..len]), desc.AdapterLuid))
    }
}

/// The place of the first card of `listed` that `create_host_device` tries:
/// not a software adapter (a card without a description is tried too).
fn first_tried(listed: &[Option<DXGI_ADAPTER_DESC1>]) -> Option<usize> {
    listed.iter().position(|desc| {
        desc.is_none_or(|desc| desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) == 0)
    })
}

/// Matches Streamline's per-present `setDynamicMFGParams failed` log line on
/// Wine/dxvk-nvapi, which lacks `NvAPI_D3D_SetReflexSync`.
fn is_wine_rsync_mfg_noise(text: &str) -> bool {
    text.contains("setDynamicMFGParams failed")
}

unsafe extern "C" fn log_message(kind: u32, message: *const c_char) {
    if message.is_null() {
        return;
    }
    // SAFETY: a NUL-terminated message for the call.
    let text = unsafe { CStr::from_ptr(message) }.to_string_lossy();
    let text = text.trim_end();
    // (Every plugin in the folder that was not asked for says so.)
    if text.contains("since it is was not requested by the host") {
        return;
    }
    if is_wine_rsync_mfg_noise(text) && crate::host::on_wine() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            tracing::warn!(
                target: "streamline",
                "{text} (suppressed on subsequent presents: Wine/dxvk-nvapi lacks NvAPI_D3D_SetReflexSync)"
            );
        });
        return;
    }
    static SAID: AtomicU64 = AtomicU64::new(0);
    match kind {
        abi::LOG_ERROR | abi::LOG_WARN => {
            // A bound: Streamline repeats itself every frame when unhappy.
            let n = SAID.fetch_add(1, Relaxed);
            if n < 200 || n.is_multiple_of(1000) {
                if kind == abi::LOG_ERROR {
                    tracing::error!(target: "streamline", "{text}");
                } else {
                    tracing::warn!(target: "streamline", "{text}");
                }
            }
        }
        _ => tracing::debug!(target: "streamline", "{text}"),
    }
}

fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain([0]).collect()
}

/// Plugin and NGX feature search folders passed to `slInit`: Streamline's own
/// folder always comes first (so Streamline loads its plugins from there),
/// followed by the DLSS model folder (`VCRR_DLSS_PATH` / `<exe>\dlss`) when
/// distinct. Streamline's `sl.common` forwards all `paths_to_plugins` entries
/// to `NVSDK_NGX_FeatureCommonInfo::PathListInfo` on `slSetD3DDevice`, so
/// omitting the DLSS folder causes vcrr's subsequent NGX DLSS Super Resolution
/// init to fail with `0xBAD00004` (`FeatureNotFound`) unless `nvngx_dlss.dll`
/// is duplicated into `<exe>\streamline` (issue #1080).
fn plugin_search_paths(streamline_dir: &Path, dlss_dir: Option<&Path>) -> Vec<PathBuf> {
    let primary = std::path::absolute(streamline_dir).unwrap_or_else(|_| streamline_dir.to_path_buf());
    let mut dirs = vec![primary.clone()];
    if let Some(dlss) = dlss_dir {
        let secondary = std::path::absolute(dlss).unwrap_or_else(|_| dlss.to_path_buf());
        if !same_path(&primary, &secondary) {
            dirs.push(secondary);
        }
    }
    dirs
}

fn same_path(a: &Path, b: &Path) -> bool {
    if let (Ok(ca), Ok(cb)) = (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        return ca == cb;
    }
    let norm = |p: &Path| {
        p.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .replace('/', "\\")
            .to_ascii_lowercase()
    };
    norm(a) == norm(b)
}

/// The interposer is NVIDIA's, by its Authenticode signature.
fn verify_signature(path: &Path) -> Result<(), String> {
    use windows_sys::Win32::Security::WinTrust::*;
    let file = wide(path);
    let mut info = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: file.as_ptr(),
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
    // SAFETY: filled structures that live through both calls.
    let code = unsafe { WinVerifyTrust(std::ptr::null_mut(), &mut action, (&raw mut data).cast()) };
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    // SAFETY: as above; closes the state the first call opened.
    unsafe { WinVerifyTrust(std::ptr::null_mut(), &mut action, (&raw mut data).cast()) };
    if code == 0 {
        Ok(())
    } else {
        Err(format!(
            "{} is not validly signed ({:#x}; VCRR_STREAMLINE_VERIFY=0 skips the check)",
            path.display(),
            code as u32
        ))
    }
}

fn load(path: &Path) -> Result<Sl, String> {
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    let file = wide(path);
    // Its own folder and System32 only, never the current folder.
    // SAFETY: a NUL-terminated full path.
    let module =
        unsafe { LoadLibraryExW(file.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32) };
    if module.is_null() {
        return Err(format!("{INTERPOSER} did not load ({})", std::io::Error::last_os_error()));
    }
    let library = Library(module);
    let find = |name: &CStr| {
        // SAFETY: a loaded module and a NUL-terminated name.
        unsafe { GetProcAddress(module, name.as_ptr().cast()) }
            .map(|f| f as *const c_void)
            .ok_or_else(|| format!("{INTERPOSER} has no {}", name.to_string_lossy()))
    };
    macro_rules! get {
        ($name:literal, $t:ty) => {
            // SAFETY: the export of that name has the header's signature.
            unsafe { std::mem::transmute::<*const c_void, $t>(find($name)?) }
        };
    }
    Ok(Sl {
        init: get!(c"slInit", abi::SlInit),
        is_feature_supported: get!(c"slIsFeatureSupported", abi::SlIsFeatureSupported),
        set_tag_for_frame: get!(c"slSetTagForFrame", abi::SlSetTagForFrame),
        get_feature_requirements: get!(c"slGetFeatureRequirements", abi::SlGetFeatureRequirements),
        get_feature_version: get!(c"slGetFeatureVersion", abi::SlGetFeatureVersion),
        upgrade_interface: get!(c"slUpgradeInterface", abi::SlUpgradeInterface),
        set_constants: get!(c"slSetConstants", abi::SlSetConstants),
        get_native_interface: get!(c"slGetNativeInterface", abi::SlGetNativeInterface),
        get_feature_function: get!(c"slGetFeatureFunction", abi::SlGetFeatureFunction),
        get_new_frame_token: get!(c"slGetNewFrameToken", abi::SlGetNewFrameToken),
        set_d3d_device: get!(c"slSetD3DDevice", abi::SlSetD3DDevice),
        _library: library,
    })
}

fn log_version(sl: &Sl, feature: u32, name: &str) {
    let mut version = abi::FeatureVersion {
        base: abi::BaseStructure::new(abi::FEATURE_VERSION, 1),
        version_sl: abi::Version::default(),
        version_ngx: abi::Version::default(),
    };
    // SAFETY: a structure to fill.
    let code = unsafe { (sl.get_feature_version)(feature, &mut version) };
    if code == 0 {
        tracing::info!(streamline = %version.version_sl, ngx = %version.version_ngx, "Streamline: {name} loaded");
    }
}

/// Why Streamline stays out: the host device was made on another card than
/// its support was checked on (that card could not make the device the
/// layer needs, and `create_host_device` went on to the next one).
fn another_card(
    checked: Option<windows::Win32::Foundation::LUID>,
    made: windows::Win32::Foundation::LUID,
) -> Option<String> {
    let checked = checked?;
    (checked != made)
        .then(|| "the device was made on a different card from the one checked".to_owned())
}

#[cfg(test)]
mod card_tests {
    use super::{another_card, first_tried};
    use windows::Win32::Foundation::LUID;
    use windows::Win32::Graphics::Dxgi::{DXGI_ADAPTER_DESC1, DXGI_ADAPTER_FLAG_SOFTWARE};

    fn luid(low: u32) -> LUID {
        LUID {
            LowPart: low,
            HighPart: 0,
        }
    }

    fn card(low: u32, software: bool) -> DXGI_ADAPTER_DESC1 {
        DXGI_ADAPTER_DESC1 {
            AdapterLuid: luid(low),
            Flags: if software {
                DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32
            } else {
                0
            },
            ..Default::default()
        }
    }

    /// #617: checked on the integrated GPU, device made on the dedicated one.
    #[test]
    fn streamline_stays_out_when_the_device_is_on_another_card() {
        assert_eq!(another_card(Some(luid(1)), luid(1)), None);
        assert_eq!(another_card(None, luid(1)), None);
        assert!(
            another_card(Some(luid(2)), luid(1)).is_some_and(|why| why.contains("different card"))
        );
    }

    #[test]
    fn the_first_hardware_card_of_the_order_is_checked() {
        let order = [
            Some(card(9, true)),
            Some(card(1, false)),
            Some(card(2, false)),
        ];
        assert_eq!(first_tried(&order), Some(1));
        // A card without a description is tried, as create_host_device does.
        assert_eq!(first_tried(&[Some(card(9, true)), None]), Some(1));
        assert_eq!(first_tried(&[Some(card(9, true))]), None);
        assert_eq!(first_tried(&[]), None);
    }
}

/// The host device is made: it is handed to Streamline, and the direct
/// queue is made through Streamline's device proxy. The native queue behind
/// that proxy is returned for the host's own submissions (the swap chain is
/// made on the proxy, [`swap_chain_factory`]); `None`: the host makes its
/// queue as before.
pub(crate) fn device_made(device: &ID3D12Device) -> Option<ID3D12CommandQueue> {
    if !SUPPORTED.load(Acquire) {
        return None;
    }
    // SAFETY: a plain query of the device.
    let made = unsafe { device.GetAdapterLuid() };
    if let Some(why) = another_card(CHECKED_ON.get().copied(), made) {
        SUPPORTED.store(false, Release);
        tracing::warn!("Streamline frame generation: {why}; vcrr's own present stays");
        let _ = WHY_NOT.set(why);
        return None;
    }
    let sl = SL.get()?;
    // slSetD3DDevice starts NGX, which loads nvngx_dlssg.dll and gives
    // Streamline its most generated frames once: with the built-in unlocker
    // on Ada the gate is patched as it loads, else Streamline keeps 1 (2x).
    crate::mfg::arm_early_unlock();
    // SAFETY: the native device.
    let code = unsafe { (sl.set_d3d_device)(device.as_raw()) };
    crate::mfg::early_unlock_report();
    if code != 0 {
        tracing::warn!("Streamline: slSetD3DDevice failed: {} ({code}); frame generation through it stays off", abi::result_name(code));
        return None;
    }
    let function = |feature: u32, name: &CStr| -> Option<*mut c_void> {
        let mut f = std::ptr::null_mut();
        // SAFETY: a NUL-terminated name and an out pointer.
        let code = unsafe { (sl.get_feature_function)(feature, name.as_ptr(), &mut f) };
        if code != 0 || f.is_null() {
            tracing::warn!("Streamline: no {} ({}, {code})", name.to_string_lossy(), abi::result_name(code));
            return None;
        }
        Some(f)
    };
    macro_rules! f {
        ($feature:expr, $name:literal, $t:ty) => {
            // SAFETY: the function of that name has the header's signature.
            function($feature, $name).map(|f| unsafe { std::mem::transmute::<*mut c_void, $t>(f) })
        };
    }
    let functions = Functions {
        dlssg_set_options: f!(abi::FEATURE_DLSS_G, c"slDLSSGSetOptions", abi::SlDlssgSetOptions),
        dlssg_get_state: f!(abi::FEATURE_DLSS_G, c"slDLSSGGetState", abi::SlDlssgGetState),
        reflex_set_options: f!(abi::FEATURE_REFLEX, c"slReflexSetOptions", abi::SlReflexSetOptions),
        reflex_sleep: f!(abi::FEATURE_REFLEX, c"slReflexSleep", abi::SlReflexSleep),
        pcl_set_marker: f!(abi::FEATURE_PCL, c"slPCLSetMarker", abi::SlPclSetMarker),
    };
    log_version(sl, abi::FEATURE_DLSS_G, "DLSS Frame Generation");
    log_version(sl, abi::FEATURE_REFLEX, "Reflex");
    let reflex = functions.reflex_set_options.is_some() && functions.reflex_sleep.is_some() && functions.pcl_set_marker.is_some();
    let have = reflex && functions.dlssg_set_options.is_some() && functions.dlssg_get_state.is_some();
    let _ = FUNCTIONS.set(functions);
    REFLEX_READY.store(reflex, Release);
    let queue = if have { proxied_queue(sl, device) } else { None };
    FG_READY.store(queue.is_some(), Release);
    if queue.is_none() {
        tracing::warn!("Streamline: DLSS Frame Generation stays off: the device hand-over did not complete");
    }
    queue
}

fn proxied_queue(sl: &Sl, device: &ID3D12Device) -> Option<ID3D12CommandQueue> {
    let mut raw = device.as_raw();
    // SAFETY: an owned reference of ours; on success `raw` is a new proxy
    // that holds its own reference to the device.
    let code = unsafe { (sl.upgrade_interface)(&mut raw) };
    if code != 0 || raw.is_null() || raw == device.as_raw() {
        tracing::warn!("Streamline: the device was not upgraded: {} ({code})", abi::result_name(code));
        return None;
    }
    // SAFETY: the proxy's one reference, now ours.
    let proxy_device = unsafe { ID3D12Device::from_raw(raw) };
    let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
    // SAFETY: plain queue creation through the proxy.
    let proxy_queue: ID3D12CommandQueue = match unsafe { proxy_device.CreateCommandQueue(&desc) } {
        Ok(q) => q,
        Err(e) => {
            tracing::warn!(error = %e, "Streamline: no queue from the device proxy");
            return None;
        }
    };
    let mut native = std::ptr::null_mut();
    // SAFETY: a proxy queue; the native one comes back with a reference.
    let code = unsafe { (sl.get_native_interface)(proxy_queue.as_raw(), &mut native) };
    if code != 0 || native.is_null() {
        tracing::warn!("Streamline: no native queue behind the proxy: {} ({code})", abi::result_name(code));
        return None;
    }
    // SAFETY: the reference slGetNativeInterface added.
    let native = unsafe { ID3D12CommandQueue::from_raw(native) };
    tracing::info!("Streamline: the direct queue was made through the device proxy (frame generation)");
    let _ = PROXIES.set(Proxies { _device: proxy_device, queue: proxy_queue });
    Some(native)
}

/// Streamline's proxy of `factory` and its proxy of the direct queue, for
/// the swap chain; `None` where frame generation through it is not ready.
pub(crate) fn swap_chain_factory(factory: &IDXGIFactory2) -> Option<(IDXGIFactory2, ID3D12CommandQueue)> {
    if !FG_READY.load(Acquire) {
        return None;
    }
    let sl = SL.get()?;
    let queue = PROXIES.get()?.queue.clone();
    let mut raw = factory.as_raw();
    // SAFETY: as for the device: a new proxy with its own reference.
    let code = unsafe { (sl.upgrade_interface)(&mut raw) };
    if code != 0 || raw.is_null() || raw == factory.as_raw() {
        tracing::warn!("Streamline: the DXGI factory was not upgraded: {} ({code})", abi::result_name(code));
        FG_READY.store(false, Release);
        return None;
    }
    // SAFETY: the proxy's reference, now ours.
    Some((unsafe { IDXGIFactory2::from_raw(raw) }, queue))
}

pub(crate) fn swap_chain_made(proxied: bool, error: Option<&windows::core::Error>) {
    SWAP_CHAIN_PROXIED.store(proxied, Release);
    if proxied {
        tracing::info!(buffers = buffers(), "Streamline: our swap chain is Streamline's proxy; DLSS Frame Generation runs on its presents");
    } else {
        FG_READY.store(false, Release);
        tracing::warn!(
            error = error.map(|e| e.to_string()).unwrap_or_default(),
            "Streamline: the swap chain could not be made through the proxy; made as before, frame generation off"
        );
    }
}

fn frame_token(sl: &Sl, index: u32) -> Option<*mut abi::FrameToken> {
    let mut token = std::ptr::null_mut();
    // SAFETY: an out pointer and an index.
    let code = unsafe { (sl.get_new_frame_token)(&mut token, &index) };
    (code == 0 && !token.is_null()).then_some(token)
}

/// Frame numbers given to Streamline are 32-bit and never 0.
fn index(frame: u64) -> u32 {
    (frame as u32).max(1)
}

// Reflex through Streamline, for `crate::reflex` (same frame numbers, same
// marker kinds: SL's PCL markers are NVAPI's).

/// `slReflexSetOptions`: 0 off, 1 low latency, 2 with boost. The SL result.
pub(crate) fn reflex_set(mode: u32) -> i32 {
    let Some(set) = FUNCTIONS.get().and_then(|f| f.reflex_set_options) else { return -1 };
    let options = abi::ReflexOptions {
        base: abi::BaseStructure::new(abi::REFLEX_OPTIONS, 1),
        mode,
        frame_limit_us: 0,
        use_markers_to_optimize: false,
        virtual_key: 0,
        id_thread: 0,
    };
    // SAFETY: filled options.
    unsafe { set(&options) }
}

/// `slReflexSleep` for frame `frame`.
pub(crate) fn reflex_sleep(frame: u64) -> i32 {
    let (Some(sl), Some(sleep)) = (SL.get(), FUNCTIONS.get().and_then(|f| f.reflex_sleep)) else { return -1 };
    let Some(token) = frame_token(sl, index(frame)) else { return -1 };
    // SAFETY: a live frame token.
    unsafe { sleep(token) }
}

/// `slPCLSetMarker` of `kind` (NVAPI's numbering) for frame `frame`.
pub(crate) fn pcl_marker(frame: u64, kind: u32) -> i32 {
    let (Some(sl), Some(marker)) = (SL.get(), FUNCTIONS.get().and_then(|f| f.pcl_set_marker)) else { return -1 };
    let Some(token) = frame_token(sl, index(frame)) else { return -1 };
    // SAFETY: a live frame token.
    unsafe { marker(kind, token) }
}

// Frame generation at the present.

/// How DLSS-G stands with Streamline and what it refused: the decisions of
/// [`switch`], without its calls (unit tested).
///
/// A count `slDLSSGSetOptions` refused is not asked again at every present
/// (VODKA's 0.5.2 "persisted step-down", GPL-3.0), but it is not given up
/// for the run either: it is asked again once the count the user asks
/// changes, or once Streamline's own most (`slDLSSGGetState`) has grown
/// past what it said at the refusal. Asked again while running stepped
/// down, it is a clean re-arm over two presents, Off at one and On with
/// the count at the next, so no present gives `slDLSSGSetOptions` twice
/// for it (VODKA's `dlssg_rearm`, its #227, GPL-3.0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Arm {
    /// Frame generation on, and the frames generated to each it was asked.
    on: bool,
    generated: u32,
    /// The count refused last (0 none), the lower count we stepped down to
    /// (or ran at), the count the user asked then, and Streamline's most
    /// then (0 unknown).
    refused: u32,
    cap: u32,
    refused_wanted: u32,
    refused_most: u32,
    /// Off was given to re-arm: on with this count at the next present (0 none).
    rearm_to: u32,
}

/// What [`switch`] gives Streamline at a present.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Nothing: as it is.
    Keep,
    /// `slDLSSGSetOptions` once, on with `generated` or off.
    Set { on: bool, generated: u32 },
    /// Off now, on with `generated` at the next present.
    RearmOff { generated: u32 },
}

impl Arm {
    /// The frames to generate to each of the title's (0: off): `wanted`
    /// within `most` (DLSS-G with the unlocker), held under a refused count
    /// until the ask or Streamline's most (`sl_most`, 0 unknown) changes.
    fn target(&self, on: bool, wanted: u32, most: u32, sl_most: u32) -> u32 {
        if !on || wanted == 0 {
            return 0;
        }
        let target = wanted.min(most.max(1));
        let same_ask = wanted == self.refused_wanted && sl_most <= self.refused_most;
        if self.refused != 0 && target >= self.refused && same_ask {
            return self.cap.max(1);
        }
        target
    }

    /// What to give Streamline for `target` ([`Arm::target`]).
    fn plan(&self, target: u32) -> Step {
        if target == 0 {
            // Off already (a re-arm's Off included): nothing more to give.
            return if self.on { Step::Set { on: false, generated: 0 } } else { Step::Keep };
        }
        if !self.on {
            return Step::Set { on: true, generated: target };
        }
        if target == self.generated {
            Step::Keep
        } else if target > self.generated && self.refused != 0 {
            // Running stepped down: the higher count again, cleanly.
            Step::RearmOff { generated: target }
        } else {
            Step::Set { on: true, generated: target }
        }
    }

    /// Streamline took on with `generated` frames.
    fn took_on(&mut self, generated: u32) {
        self.on = true;
        self.generated = generated;
        self.rearm_to = 0;
        if generated >= self.refused {
            self.refused = 0;
            self.cap = 0;
        } else {
            self.cap = generated.max(1);
        }
    }

    /// Streamline took off (a re-arm's Off when `rearm_to` is not 0).
    fn took_off(&mut self, rearm_to: u32) {
        self.on = false;
        self.generated = 0;
        self.rearm_to = rearm_to;
    }

    /// Streamline refused on with `generated` frames, asked for `wanted`
    /// while it said `sl_most`.
    fn refused(&mut self, generated: u32, wanted: u32, sl_most: u32) {
        self.refused = generated;
        self.cap = if self.on { self.generated.max(1) } else { generated.saturating_sub(1).max(1) };
        self.refused_wanted = wanted;
        self.refused_most = sl_most;
    }
}

/// The counts to try after Streamline refused `generated`, in order:
/// Streamline's own most (`native`) where it is lower, then one.
fn fallbacks(generated: u32, native: u32) -> Vec<u32> {
    let mut fallbacks = Vec::with_capacity(2);
    let native = native.clamp(1, 5);
    if generated > native {
        fallbacks.push(native);
    }
    if fallbacks.last().copied().unwrap_or(generated) > 1 {
        fallbacks.push(1);
    }
    fallbacks
}

#[derive(Default)]
struct State {
    /// What DLSS-G runs and what it refused.
    arm: Arm,
    /// The most the card generates natively, as DLSS-G reported (0 not asked yet).
    native_most: u32,
    /// The most the card generates, within DLSS-G and MFG unlocker limits (0 not asked yet).
    most: u32,
    /// The count the user asked at the last present with frame generation.
    wanted: u32,
    /// The input copies tagged last: kept until a later present.
    kept: Vec<Box<dyn std::any::Any + Send>>,
    /// Render, motion-vector and output sizes of the last usable present.
    previous_sizes: Option<[[u32; 2]; 3]>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static FG_PER: AtomicU32 = AtomicU32::new(1);
/// The most frames DLSS-G generates to each as Streamline last said
/// (`slDLSSGGetState`, 0 not said): the count its `slDLSSGSetOptions`
/// takes at most, which [`Arm::target`] reads to ask a refused count again.
static SL_MOST: AtomicU32 = AtomicU32::new(0);
static FG_STATUS: AtomicU32 = AtomicU32::new(0);
static TAGGED: AtomicU64 = AtomicU64::new(0);
static UNTAGGED: AtomicU64 = AtomicU64::new(0);
static SHOWN: AtomicU64 = AtomicU64::new(0);
static PRESENTS: AtomicU64 = AtomicU64::new(0);
/// Presents in a row with frame generation on at which DLSS-G said it showed
/// no generated frame ([`quiet_step`]).
static QUIET: AtomicU32 = AtomicU32::new(0);
/// Whether DLSS-G has shown a generated frame in this run: the generator
/// started on this card, so a later quiet stretch is one where it stopped.
static EVER_SHOWN: AtomicBool = AtomicBool::new(false);

/// So many presents in a row with frame generation on and no generated frame
/// shown: the generator did not start (about ten seconds of play; DLSS-G
/// shows generated frames from its first presents on).
const QUIET_PRESENTS: u32 = 600;

/// The count of presents in a row without a generated frame after one more
/// at which `shown` frames were shown for the title's one, and whether this
/// present is the one at which it is said ([`QUIET_PRESENTS`], once until a
/// generated frame is shown again).
fn quiet_step(quiet: u32, shown: u32) -> (u32, bool) {
    if shown > 1 {
        return (0, false);
    }
    let quiet = quiet.saturating_add(1);
    (quiet, quiet == QUIET_PRESENTS)
}

/// What `quiet` presents in a row with frame generation on and no
/// generated frame shown are.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Quiet {
    /// Fewer than [`QUIET_PRESENTS`], or OptiScaler beside `vcrr.exe`: the
    /// frames are then its generator's, and DLSS-G's count of them is not
    /// its account.
    No,
    /// No generated frame shown in this run at all: whatever answers for
    /// DLSS-G accepted the options and generates nothing. That is what MFG
    /// Unlocker does on RTX 20/30 when its own start fails ("DLSS frame
    /// generation could not start on this GPU", #4478): Streamline says
    /// supported, the options are taken, and every present shows the
    /// title's frame alone.
    NeverStarted,
    /// Generated frames were shown earlier in the run, then none: the
    /// generator works on this card, so the unlocker's advice is not for it.
    Stopped,
}

fn quiet_kind(quiet: u32, optiscaler: bool, ever_shown: bool) -> Quiet {
    if quiet < QUIET_PRESENTS || optiscaler {
        Quiet::No
    } else if ever_shown {
        Quiet::Stopped
    } else {
        Quiet::NeverStarted
    }
}

/// What to do about [`Quiet::NeverStarted`], for the log and the menu's status.
const REFUSED_ADVICE: &str = "with MFG Unlocker on an RTX 20/30 card add OptiScaler (FGInput=dlssg, FGOutput=xefg), or set the frame generator to FSR and remove the unlocker: docs/frame-generation.md";

/// Where the picture is in a back buffer of `size`: the part `bars` (the
/// window's aspect viewport) covers, or all of it where there are no bars.
fn picture_in(bars: Option<D3D12_VIEWPORT>, size: [u32; 2]) -> abi::Extent {
    bars.map_or(abi::Extent::sized(size), |v| picture_extent(&v))
}

/// The back buffer's pixels a viewport covers (the pixels whose centres
/// are inside it), as Streamline's extent.
fn picture_extent(v: &D3D12_VIEWPORT) -> abi::Extent {
    let edge = |x: f32| (x - 0.5).ceil().max(0.0) as u32;
    let (left, top) = (edge(v.TopLeftX), edge(v.TopLeftY));
    abi::Extent {
        top,
        left,
        width: edge(v.TopLeftX + v.Width).saturating_sub(left),
        height: edge(v.TopLeftY + v.Height).saturating_sub(top),
    }
}

static HUDLESS: Mutex<Option<(Vec<ID3D12Resource>, usize, [u32; 2], i32)>> = Mutex::new(None);

/// The next texture in Streamline's hudless colour ring, in `INPUT_STATE`
/// (`NON_PIXEL_SHADER_RESOURCE`) between presents, sized to `window` and
/// `format`. Ring depth covers `kept_limit(buffers())` plus headroom.
fn next_hudless_texture(window: [u32; 2], format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT) -> Option<ID3D12Resource> {
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
    let mut slot = HUDLESS.lock().unwrap_or_else(|e| e.into_inner());
    if slot.as_ref().is_none_or(|(_, _, w, f)| *w != window || *f != format.0) {
        let count = kept_limit(buffers()).saturating_add(2);
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(window[0]),
            Height: window[1],
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            ..Default::default()
        };
        let made = (0..count)
            .map(|_| crate::dlssfg::texture(&desc, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE))
            .collect::<Option<Vec<_>>>()?;
        *slot = Some((made, 0, window, format.0));
    }
    let (textures, next, _, _) = slot.as_mut()?;
    let at = *next % textures.len();
    *next = at + 1;
    Some(textures[at].clone())
}

/// Records a copy or plane pass of the frame's colour without the title's
/// interface into Streamline's hudless ring on `list` before present:
/// `shown` directly when HUD planes (`multi_plane`) are separate, else the
/// pre-composite `hudless_copy` (`crate::hudless`). Leaves `shown` and
/// `hudless_copy` in the states they entered in and returns the ring texture
/// in `INPUT_STATE`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn record_hudless(
    host: &crate::host::Host,
    list: &windows::Win32::Graphics::Direct3D12::ID3D12GraphicsCommandList,
    shown: &ID3D12Resource,
    multi_plane: bool,
    whole: bool,
    hudless_copy: Option<&ID3D12Resource>,
    window: [u32; 2],
    format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT,
) -> Option<ID3D12Resource> {
    use windows::Win32::Graphics::Direct3D12::*;
    if crate::dlssfg::asked_count() == 0 || (!multi_plane && hudless_copy.is_none()) {
        return None;
    }
    let target = next_hudless_texture(window, format)?;
    let bar = |res: &ID3D12Resource, before, after| crate::host::transition(res, before, after);
    // SAFETY: `list` is open; `shown` is in COPY_SOURCE (if `whole`) or
    // SHADER_RESOURCE; `hudless_copy` is in COPY_DEST; `target` is in
    // NON_PIXEL_SHADER_RESOURCE and restored to it before returning.
    unsafe {
        if multi_plane {
            if whole {
                list.ResourceBarrier(&[bar(&target, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST)]);
                list.CopyResource(&target, shown);
                list.ResourceBarrier(&[bar(&target, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE)]);
            } else {
                list.ResourceBarrier(&[bar(&target, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
                let drawn = crate::planes::record(host, list, &target, window, format, shown, format, false);
                list.ResourceBarrier(&[bar(&target, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE)]);
                if !drawn {
                    return None;
                }
            }
            return Some(target);
        }
        let copy = hudless_copy?;
        let desc = copy.GetDesc();
        if whole && desc.Width == u64::from(window[0]) && desc.Height == window[1] && desc.Format == format {
            list.ResourceBarrier(&[
                bar(&target, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST),
                bar(copy, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE),
            ]);
            list.CopyResource(&target, copy);
            list.ResourceBarrier(&[
                bar(copy, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COPY_DEST),
                bar(&target, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE),
            ]);
            Some(target)
        } else {
            list.ResourceBarrier(&[
                bar(&target, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET),
                bar(copy, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE),
            ]);
            let drawn = crate::planes::record(host, list, &target, window, format, copy, desc.Format, false);
            list.ResourceBarrier(&[
                bar(copy, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST),
                bar(&target, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE),
            ]);
            drawn.then_some(target)
        }
    }
}

/// Before the present of frame `frame` (its Reflex number) of a picture of
/// `size` (the back buffer's): the frame's constants and tags, and frame
/// generation switched as the layer's setting asks. Call only on a swap
/// chain that is Streamline's ([`live`]).
pub(crate) fn before_present(frame: u64, size: [u32; 2], hudless: Option<windows::Win32::Graphics::Direct3D12::ID3D12Resource>) {
    if !live() {
        return;
    }
    let (Some(sl), Some(functions)) = (SL.get(), FUNCTIONS.get()) else { return };
    PRESENTS.fetch_add(1, Relaxed);
    let wanted = crate::dlssfg::asked_count();
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = state.get_or_insert_with(State::default);
    let inputs = crate::dlssfg::for_streamline(wanted != 0 && frame != 0);
    let previous_sizes = state.previous_sizes.take();
    if frame == 0 {
        // Reflex is not active: no frame number, no markers, no generation.
        if wanted != 0 {
            once!(warn, "Streamline: a present without a Reflex frame number (Reflex refused?): frame generation needs Reflex");
        }
        switch(functions, state, false, wanted, size);
        return;
    }
    let Some(token) = frame_token(sl, index(frame)) else {
        once!(warn, frame, "Streamline: no frame token");
        switch(functions, state, false, wanted, size);
        return;
    };
    let viewport = abi::ViewportHandle::new(VIEWPORT_FG);
    let sizes = inputs.as_ref().map(|f| [f.render, f.vectors_size, size]);
    let tagged = inputs.as_ref().is_some_and(|f| {
        let constants = f.constants(previous_sizes != sizes);
        // SAFETY: constants for this frame and viewport.
        let code = unsafe { (sl.set_constants)(&constants, token, &viewport) };
        if code != 0 {
            once!(warn, "Streamline: slSetConstants: {} ({code})", abi::result_name(code));
            return false;
        }
        let mut depth = abi::Resource::texture(f.depth.as_raw(), INPUT_STATE);
        let mut vectors = abi::Resource::texture(f.vectors.as_raw(), INPUT_STATE);
        // Where the picture is in the back buffer: all of it, or the middle
        // with bars where the window's aspect differs (`planes::aspect_viewport`).
        // Untold, DLSS-G lays the depth and vectors over the whole buffer, the
        // bars included, so they miss the picture and every edge that moves
        // gets a halo in the generated frames (a 2560x1440 swap chain on a
        // 3440x1440 monitor: each vector 1.34x too wide).
        let picture = picture_in(crate::planes::aspect_viewport(size), size);
        let mut hudless_res = hudless.as_ref().map(|t| abi::Resource::texture(t.as_raw(), INPUT_STATE));
        let hudless_tag = match hudless_res.as_mut() {
            Some(r) => abi::ResourceTag::new(r, abi::BUFFER_HUDLESS_COLOR, abi::VALID_UNTIL_PRESENT, picture),
            None => abi::ResourceTag::new(std::ptr::null_mut(), abi::BUFFER_HUDLESS_COLOR, abi::VALID_UNTIL_PRESENT, picture),
        };
        let tags = [
            abi::ResourceTag::new(&mut depth, abi::BUFFER_DEPTH, abi::VALID_UNTIL_PRESENT, abi::Extent::sized(f.render)),
            abi::ResourceTag::new(&mut vectors, abi::BUFFER_MOTION_VECTORS, abi::VALID_UNTIL_PRESENT, abi::Extent::sized(f.vectors_size)),
            abi::ResourceTag::new(std::ptr::null_mut(), abi::BUFFER_BACKBUFFER, abi::VALID_UNTIL_PRESENT, picture),
            hudless_tag,
        ];
        // SAFETY: tags of live textures of ours in their state of rest;
        // the lists that wrote them were submitted before this present.
        let code = unsafe { (sl.set_tag_for_frame)(token, &viewport, tags.as_ptr(), tags.len() as u32, std::ptr::null_mut()) };
        if code != 0 {
            once!(warn, "Streamline: slSetTagForFrame: {} ({code})", abi::result_name(code));
            return false;
        }
        once!(
            info,
            render = ?f.render,
            motion_vectors = ?f.vectors_size,
            back_buffer = ?size,
            camera = f.has_camera(),
            hudless = hudless.is_some(),
            near = constants.camera_near,
            far = constants.camera_far,
            fov = constants.camera_fov,
            depth_inverted = constants.depth_inverted,
            jitter = ?constants.jitter_offset,
            mvec_scale = ?constants.mvec_scale,
            picture = ?picture,
            "Streamline: the first frame with depth and motion vectors tagged"
        );
        true
    });
    if !tagged && state.arm.on {
        // A menu, load or rejected input invalidates the previous tags.
        let tags = [abi::BUFFER_DEPTH, abi::BUFFER_MOTION_VECTORS, abi::BUFFER_BACKBUFFER, abi::BUFFER_HUDLESS_COLOR]
            .map(|kind| abi::ResourceTag::new(std::ptr::null_mut(), kind, abi::VALID_UNTIL_PRESENT, abi::Extent::sized(size)));
        // SAFETY: null tags.
        unsafe { (sl.set_tag_for_frame)(token, &viewport, tags.as_ptr(), tags.len() as u32, std::ptr::null_mut()) };
    }
    if tagged { &TAGGED } else { &UNTAGGED }.fetch_add(1, Relaxed);
    if let Some(f) = inputs {
        state.kept.push(Box::new((f.keep, hudless)));
        let keep_limit = kept_limit(buffers());
        while state.kept.len() > keep_limit {
            let old = state.kept.remove(0);
            crate::host::retire(old);
        }
    }
    switch(functions, state, tagged, wanted, size);
    if tagged && state.arm.on {
        state.previous_sizes = sizes;
    }
}

/// Keeps enough prior tagged input textures alive to cover the proxy
/// swapchain depth plus two frames in flight.
fn kept_limit(swapchain_buffers: u32) -> usize {
    (swapchain_buffers as usize).saturating_add(2)
}

fn switch(functions: &Functions, state: &mut State, on: bool, wanted: u32, size: [u32; 2]) {
    let Some(set_options) = functions.dlssg_set_options else { return };
    let viewport = abi::ViewportHandle::new(VIEWPORT_FG);
    let on = on && wanted != 0;
    if on && state.native_most == 0 {
        crate::mfg::try_unlock_loaded_providers();
        let mut options = abi::DlssgOptions::new(abi::DLSSG_ON);
        options.num_back_buffers = buffers();
        options.color_width = size[0];
        options.color_height = size[1];
        let mut s = abi::DlssgState::default();
        // SAFETY: a structure to fill, options informing the estimate.
        let code = functions.dlssg_get_state.map_or(-1, |get| unsafe { get(&viewport, &mut s, &options) });
        crate::mfg::try_unlock_loaded_providers();
        let native_most = if code == 0 { s.num_frames_to_generate_max.clamp(1, 5) } else { 1 };
        state.native_most = native_most;
        SL_MOST.fetch_max(native_most, Relaxed);
        state.most = crate::mfg::effective_max_generated(native_most).clamp(1, 5);
        tracing::info!(most = state.most, native_most, code, "Streamline: DLSS Frame Generation: most frames generated to each on this card");
    } else if on && state.native_most != 0 {
        state.most = crate::mfg::effective_max_generated(state.native_most).clamp(1, 5);
    }
    if on {
        state.wanted = wanted;
    }
    let sl_most = SL_MOST.load(Relaxed);
    let target = state.arm.target(on, wanted, state.most, sl_most);
    let step = state.arm.plan(target);
    if step == Step::Keep {
        return;
    }
    if target != 0 {
        crate::mfg::try_unlock_loaded_providers();
    }
    let try_set = |enable: bool, gen_count: u32| -> i32 {
        let mut options = abi::DlssgOptions::new(if enable { abi::DLSSG_ON } else { abi::DLSSG_OFF });
        options.num_frames_to_generate = gen_count.max(1);
        options.flags = abi::DLSSG_RETAIN_RESOURCES_WHEN_OFF;
        options.num_back_buffers = buffers();
        options.color_width = size[0];
        options.color_height = size[1];
        options.on_error_callback = Some(present_error);
        // SAFETY: filled options for viewport 0, on the presenting thread.
        unsafe { set_options(&viewport, &options) }
    };
    let took = |code: i32| code == abi::RESULT_OK || code == abi::RESULT_WARN_OUT_OF_VRAM;
    let off_done = || {
        FG_PER.store(1, Relaxed);
        QUIET.store(0, Relaxed);
    };
    match step {
        Step::Keep => {}
        Step::RearmOff { generated } => {
            let code = try_set(false, 1);
            tracing::info!(
                running_times = state.arm.generated + 1,
                retried_times = generated + 1,
                streamline_most_times = sl_most + 1,
                code,
                result = abi::result_name(code),
                "Streamline: DLSS Frame Generation re-armed for the asked count (off now, on at the next present)"
            );
            if took(code) {
                state.arm.took_off(generated);
                off_done();
            } else {
                // Not again until the ask or Streamline's most changes.
                state.arm.refused(generated, wanted, sl_most);
            }
        }
        Step::Set { on: false, .. } => {
            let code = try_set(false, 1);
            tracing::info!(on = false, times = 1, code, result = abi::result_name(code), "Streamline: DLSS Frame Generation switched");
            if took(code) {
                state.arm.took_off(0);
                off_done();
            }
        }
        Step::Set { on: true, generated } => {
            let was_on = state.arm.on;
            let code = try_set(true, generated);
            tracing::info!(on = true, times = generated + 1, code, result = abi::result_name(code), "Streamline: DLSS Frame Generation switched");
            if took(code) {
                if !was_on {
                    crate::mfg::try_unlock_loaded_providers();
                }
                state.arm.took_on(generated);
                if !crate::mfg::gate_patched() {
                    crate::mfg::try_unlock_loaded_providers();
                    let unlocked = crate::mfg::effective_max_generated(state.native_most.max(1)).clamp(1, 5);
                    if unlocked > state.most {
                        state.most = unlocked;
                        tracing::info!(most = state.most, "Streamline: DLSS Frame Generation: Ada MFG gate unlocked after provider load");
                    }
                }
                return;
            }
            if generated <= 1 {
                return;
            }
            state.arm.refused(generated, wanted, sl_most);
            for fallback in fallbacks(generated, state.native_most) {
                let code = try_set(true, fallback);
                tracing::warn!(
                    requested_times = generated + 1,
                    fallback_times = fallback + 1,
                    streamline_most_times = sl_most + 1,
                    code,
                    result = abi::result_name(code),
                    "Streamline: slDLSSGSetOptions stepped down generated frames (asked again when the count asked or Streamline's most changes)"
                );
                if took(code) {
                    state.arm.took_on(fallback);
                    return;
                }
            }
        }
    }
}

unsafe extern "C" fn present_error(error: *const i32) {
    // SAFETY: the error for the call.
    let code = unsafe { error.as_ref() }.copied().unwrap_or(0);
    once!(warn, hresult = format_args!("{:#x}", code as u32), "Streamline: DLSS Frame Generation: a present failed");
}

/// After the present: what DLSS-G says it showed.
pub(crate) fn after_present() {
    if !live() {
        return;
    }
    let Some(get_state) = FUNCTIONS.get().and_then(|f| f.dlssg_get_state) else { return };
    let on = STATE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.arm.on);
    if !on {
        return;
    }
    let mut state = abi::DlssgState::default();
    let viewport = abi::ViewportHandle::new(VIEWPORT_FG);
    // SAFETY: a structure to fill, no options.
    let code = unsafe { get_state(&viewport, &mut state, std::ptr::null()) };
    if code != 0 {
        return;
    }
    FG_PER.store(state.num_frames_actually_presented.max(1), Relaxed);
    if state.num_frames_to_generate_max != 0 {
        SL_MOST.store(state.num_frames_to_generate_max.min(5), Relaxed);
    }
    let quiet_before = QUIET.load(Relaxed);
    let (quiet, say) = quiet_step(quiet_before, state.num_frames_actually_presented);
    QUIET.store(quiet, Relaxed);
    if state.num_frames_actually_presented > 1 {
        // The end of a stretch said as stopped, so the frame lines around it
        // can be read against it.
        if quiet_kind(quiet_before, false, EVER_SHOWN.load(Relaxed)) == Quiet::Stopped {
            tracing::info!(
                presents = quiet_before,
                "Streamline: DLSS Frame Generation shows generated frames again, after presents without any"
            );
        }
        EVER_SHOWN.store(true, Relaxed);
    }
    if say {
        match quiet_kind(quiet, crate::mfg::optiscaler().is_some(), EVER_SHOWN.load(Relaxed)) {
            Quiet::No => {}
            Quiet::NeverStarted => tracing::warn!(
                presents = quiet,
                external_unlocker = crate::mfg::external_loaded(),
                "Streamline: DLSS Frame Generation is on, but no generated frame was shown: the generator did not start; {REFUSED_ADVICE}"
            ),
            Quiet::Stopped => tracing::warn!(
                presents = quiet,
                "Streamline: DLSS Frame Generation is on and showed generated frames earlier in this run, but has shown \
                 none since: it stopped generating (a line follows when it shows them again)"
            ),
        }
    }
    SHOWN.fetch_add(u64::from(state.num_frames_actually_presented), Relaxed);
    let before = FG_STATUS.swap(state.status, Relaxed);
    if state.status != before {
        tracing::warn!(
            status = format_args!("{:#x}", state.status),
            "Streamline: DLSS Frame Generation status changed (0 ok, 1 output too small, 2 Reflex not seen, 4 HDR format, 8 constants invalid, 16 back buffer index not asked)"
        );
    }
}

/// Before the swap chain's buffers are made again: frame generation off
/// (asked on again at the next present).
pub(crate) fn resizing() {
    if !live() {
        return;
    }
    let Some(set_options) = FUNCTIONS.get().and_then(|f| f.dlssg_set_options) else { return };
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = state.as_mut().filter(|s| s.arm.on) {
        let options = abi::DlssgOptions::new(abi::DLSSG_OFF);
        let viewport = abi::ViewportHandle::new(VIEWPORT_FG);
        // SAFETY: filled options.
        unsafe { set_options(&viewport, &options) };
        s.arm.took_off(0);
        s.previous_sizes = None;
        FG_PER.store(1, Relaxed);
        QUIET.store(0, Relaxed);
    }
    *HUDLESS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Frames shown for each of the title's, as DLSS-G last said (1: none
/// generated).
pub fn shown_per_frame() -> u32 {
    if live() { FG_PER.load(Relaxed) } else { 1 }
}

/// For the layer's menu: what Streamline does, or why it does not.
pub(crate) fn status() -> Option<String> {
    if !backend_streamline() {
        return None;
    }
    if let Some(why) = WHY_NOT.get() {
        return Some(format!("Streamline: {why}."));
    }
    if !live() {
        return Some("Streamline: not in (see the log).".to_owned());
    }
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let mut said = match state.as_ref() {
        Some(s)
            if s.arm.on
                && quiet_kind(QUIET.load(Relaxed), crate::mfg::optiscaler().is_some(), EVER_SHOWN.load(Relaxed))
                    == Quiet::NeverStarted =>
        {
            format!(
                "DLSS-G through Streamline: {}x asked, but no generated frame is shown (the generator did not start: {REFUSED_ADVICE}).",
                s.arm.generated + 1
            )
        }
        Some(s) if s.arm.on => {
            let mut said = format!("DLSS-G through Streamline: {}x (shown {}x).", s.arm.generated + 1, FG_PER.load(Relaxed));
            if let Some(held) = held_note(s.wanted, s.arm.generated, SL_MOST.load(Relaxed)) {
                said.push(' ');
                said.push_str(&held);
            }
            said
        }
        _ => "DLSS-G through Streamline: off (on at the next frame with the upscaler's inputs).".to_owned(),
    };
    drop(state);
    if let Some(note) = crate::mfg::status_note() {
        said.push(' ');
        said.push_str(&note);
    }
    Some(said)
}

/// Why fewer frames run than asked (`asked` and `running` generated to
/// each, `sl_most` Streamline's most, 0 unknown), for the menu's status.
fn held_note(asked: u32, running: u32, sl_most: u32) -> Option<String> {
    if asked <= running {
        return None;
    }
    Some(if sl_most != 0 && sl_most < asked {
        format!(
            "{}x asked: Streamline's DLSS-G takes at most {}x on this card (asked again when that changes or another count is picked).",
            asked + 1,
            sl_most + 1
        )
    } else {
        format!("{}x asked: Streamline refused it (see the log; asked again when another count is picked).", asked + 1)
    })
}

/// A line for the frame-rate report.
#[allow(dead_code)]
pub(crate) fn line(frames: f64) {
    if !live() {
        return;
    }
    let presents = PRESENTS.swap(0, Relaxed);
    if presents == 0 {
        return;
    }
    tracing::debug!(
        "  Streamline frame generation: {presents} presents ({:.2} per title frame), {} tagged, {} without inputs, {} frames shown by DLSS-G, status {:#x}",
        presents as f64 / frames.max(1.0),
        TAGGED.swap(0, Relaxed),
        UNTAGGED.swap(0, Relaxed),
        SHOWN.swap(0, Relaxed),
        FG_STATUS.load(Relaxed),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamline_swap_chain_takes_two_buffers_unless_told() {
        assert_eq!(buffers_from(None, DEFAULT_BUFFERS), 2);
        assert_eq!(buffers_from(None, SKODAR_BUFFERS), 3);
        assert_eq!(buffers_from(Some(" 4 "), SKODAR_BUFFERS), 4);
        assert_eq!(buffers_from(Some("9"), DEFAULT_BUFFERS), 2);
        assert_eq!(buffers_from(Some("1"), DEFAULT_BUFFERS), 2);
        assert_eq!(buffers_from(Some("x"), DEFAULT_BUFFERS), 2);
    }

    #[test]
    fn skodar_takes_more_buffers_for_more_generated_frames_and_streamline_stays_at_two() {
        assert_eq!(buffers_for(0), 2);
        assert_eq!(buffers_for(1), 2);
        assert_eq!(buffers_for(2), 4, "3x: one more than the three frames shown");
        assert_eq!(buffers_for(3), 5, "4x");
        assert_eq!(buffers_for(9), 7, "held at 6x");
        for asked in 0..=5 {
            assert_eq!(default_buffers(false, asked), DEFAULT_BUFFERS, "the streamline backend's pacing is unchanged");
        }
        assert_eq!(default_buffers(true, 0), SKODAR_BUFFERS);
        assert_eq!(default_buffers(true, 1), SKODAR_BUFFERS);
        assert_eq!(default_buffers(true, 2), 4);
        assert_eq!(default_buffers(true, 3), 5);
    }

    /// One present of [`switch`]'s decisions against a pretend Streamline
    /// that takes on with at most `takes` generated frames: the calls given.
    fn present(arm: &mut Arm, on: bool, wanted: u32, most: u32, sl_most: u32, takes: u32) -> Vec<(bool, u32)> {
        let mut calls = Vec::new();
        let target = arm.target(on, wanted, most, sl_most);
        match arm.plan(target) {
            Step::Keep => {}
            Step::RearmOff { generated } => {
                calls.push((false, 0));
                arm.took_off(generated);
            }
            Step::Set { on: false, .. } => {
                calls.push((false, 0));
                arm.took_off(0);
            }
            Step::Set { on: true, generated } => {
                calls.push((true, generated));
                if generated <= takes {
                    arm.took_on(generated);
                } else if generated > 1 {
                    arm.refused(generated, wanted, sl_most);
                    for f in fallbacks(generated, sl_most.max(1)) {
                        calls.push((true, f));
                        if f <= takes {
                            arm.took_on(f);
                            break;
                        }
                    }
                }
            }
        }
        calls
    }

    #[test]
    fn a_refused_count_steps_down_once_and_is_not_asked_at_every_present() {
        let mut arm = Arm::default();
        // 3x asked, the unlocker says 6x, Streamline says (and takes) 2x.
        assert_eq!(present(&mut arm, true, 2, 5, 1, 1), vec![(true, 2), (true, 1)]);
        assert!(arm.on);
        assert_eq!(arm.generated, 1);
        for _ in 0..100 {
            assert_eq!(present(&mut arm, true, 2, 5, 1, 1), vec![], "no churn of slDLSSGSetOptions");
        }
        // A menu: off, then on again at 2x, not at the refused 3x.
        assert_eq!(present(&mut arm, false, 2, 5, 1, 1), vec![(false, 0)]);
        assert_eq!(present(&mut arm, true, 2, 5, 1, 1), vec![(true, 1)]);
    }

    #[test]
    fn the_refused_count_is_asked_again_by_a_clean_rearm_when_streamline_offers_more() {
        let mut arm = Arm::default();
        present(&mut arm, true, 2, 5, 1, 1);
        // Streamline now says 6x: off at this present, on at 3x at the next,
        // one slDLSSGSetOptions each.
        assert_eq!(present(&mut arm, true, 2, 5, 5, 5), vec![(false, 0)]);
        assert!(!arm.on);
        assert_eq!(arm.rearm_to, 2);
        assert_eq!(present(&mut arm, true, 2, 5, 5, 5), vec![(true, 2)]);
        assert_eq!((arm.on, arm.generated, arm.refused, arm.rearm_to), (true, 2, 0, 0));
        assert_eq!(present(&mut arm, true, 2, 5, 5, 5), vec![]);
    }

    #[test]
    fn a_new_count_asked_is_tried_once_after_a_step_down() {
        let mut arm = Arm::default();
        present(&mut arm, true, 2, 5, 1, 1);
        // 4x picked: a re-arm, refused again, stepped down, then quiet.
        assert_eq!(present(&mut arm, true, 3, 5, 1, 1), vec![(false, 0)]);
        assert_eq!(present(&mut arm, true, 3, 5, 1, 1), vec![(true, 3), (true, 1)]);
        assert_eq!(present(&mut arm, true, 3, 5, 1, 1), vec![]);
        assert_eq!(arm.generated, 1);
        // 2x picked: below the refused count, given at once with no re-arm.
        let mut arm = Arm::default();
        present(&mut arm, true, 2, 5, 1, 1);
        assert_eq!(present(&mut arm, true, 1, 5, 1, 1), vec![]);
    }

    #[test]
    fn a_rearm_off_then_off_asked_gives_no_second_off() {
        let mut arm = Arm::default();
        present(&mut arm, true, 2, 5, 1, 1);
        assert_eq!(present(&mut arm, true, 2, 5, 5, 5), vec![(false, 0)]);
        // Frame generation turned off before the re-arm's on.
        assert_eq!(present(&mut arm, false, 2, 5, 5, 5), vec![]);
        assert_eq!(present(&mut arm, true, 2, 5, 5, 5), vec![(true, 2)]);
    }

    #[test]
    fn with_frame_generation_off_nothing_is_given() {
        let mut arm = Arm::default();
        for _ in 0..10 {
            assert_eq!(present(&mut arm, false, 0, 5, 5, 5), vec![]);
            assert_eq!(present(&mut arm, true, 0, 5, 5, 5), vec![]);
        }
        assert_eq!(arm, Arm::default());
    }

    #[test]
    fn counts_the_card_takes_switch_directly_while_on() {
        let mut arm = Arm::default();
        assert_eq!(present(&mut arm, true, 1, 5, 5, 5), vec![(true, 1)]);
        assert_eq!(present(&mut arm, true, 3, 5, 5, 5), vec![(true, 3)]);
        assert_eq!(present(&mut arm, true, 2, 5, 5, 5), vec![(true, 2)]);
        // Held to the unlocker's most.
        assert_eq!(present(&mut arm, true, 5, 3, 5, 5), vec![(true, 3)]);
    }

    #[test]
    fn step_down_tries_streamlines_most_then_one() {
        assert_eq!(fallbacks(3, 2), vec![2, 1]);
        assert_eq!(fallbacks(3, 1), vec![1]);
        assert_eq!(fallbacks(2, 5), vec![1]);
        assert_eq!(fallbacks(1, 1), Vec::<u32>::new());
    }

    #[test]
    fn the_menu_says_why_fewer_frames_run_than_asked() {
        assert_eq!(held_note(1, 1, 1), None);
        assert_eq!(held_note(2, 2, 5), None);
        assert!(held_note(2, 1, 1).is_some_and(|n| n.starts_with("3x asked") && n.contains("at most 2x")));
        assert!(held_note(3, 1, 5).is_some_and(|n| n.contains("refused")));
    }

    #[test]
    fn a_barred_picture_is_its_part_of_the_back_buffer() {
        // 2560x1440 shown on 3440x1440: 1905.1 wide, centred.
        let w = 2560.0 * (2560.0 / 1440.0) / (3440.0 / 1440.0);
        let v = D3D12_VIEWPORT { TopLeftX: (2560.0 - w) / 2.0, TopLeftY: 0.0, Width: w, Height: 1440.0, MinDepth: 0.0, MaxDepth: 1.0 };
        let e = picture_extent(&v);
        assert_eq!((e.top, e.height), (0, 1440));
        assert!(e.width == 1905 || e.width == 1906, "{e:?}");
        assert!(e.left.abs_diff(2560 - e.left - e.width) <= 1, "{e:?}");
        // 2560x1440 shown on 1920x1200: 1296 high, 72 rows of bar above and below.
        let v = D3D12_VIEWPORT { TopLeftX: 0.0, TopLeftY: 72.0, Width: 2560.0, Height: 1296.0, MinDepth: 0.0, MaxDepth: 1.0 };
        assert_eq!(picture_extent(&v), abi::Extent { top: 72, left: 0, width: 2560, height: 1296 });
        // No bars (a matching aspect, or VCRR_STRETCH=1): the whole buffer, not an empty extent.
        assert_eq!(picture_in(None, [2560, 1440]), abi::Extent::sized([2560, 1440]));
        assert_eq!(picture_in(Some(v), [2560, 1440]), picture_extent(&v));
        // A viewport over all of it: the whole buffer too.
        let whole = D3D12_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: 2560.0, Height: 1440.0, MinDepth: 0.0, MaxDepth: 1.0 };
        assert_eq!(picture_extent(&whole), abi::Extent::sized([2560, 1440]));
    }

    #[test]
    fn backend_variable_asks_streamline_only_by_its_names() {
        let asks = |v: &str| asks_streamline(Some(std::ffi::OsStr::new(v)));
        assert!(asks("streamline"));
        assert!(asks("sl"));
        assert!(asks("SL"));
        assert!(asks(" Streamline\r"));
        assert!(asks("skodar"), "Skodar is the Streamline backend too");
        assert_eq!(backend_word(Some(std::ffi::OsStr::new(" Skodar "))), Some("skodar"));
        assert!(!asks_streamline(None), "unset");
        for v in ["ngx", "NGX", "", "streamlin", "1"] {
            assert!(!asks(v), "{v:?}");
        }
    }

    /// #4478: MFG Unlocker's own start failed on an RTX 3070; Streamline
    /// took the options and every present showed the title's frame alone.
    #[test]
    fn a_generator_that_never_shows_a_frame_is_said_once_and_not_with_optiscaler() {
        let mut quiet = 0;
        let mut said = 0;
        for _ in 0..QUIET_PRESENTS * 3 {
            let (next, say) = quiet_step(quiet, 1);
            quiet = next;
            said += u32::from(say);
        }
        assert_eq!(said, 1, "said once");
        assert_eq!(quiet_kind(quiet, false, false), Quiet::NeverStarted);
        assert_eq!(quiet_kind(quiet, true, false), Quiet::No, "OptiScaler's frames are not in DLSS-G's count");
        assert_eq!(quiet_kind(QUIET_PRESENTS - 1, false, false), Quiet::No);
        // DLSS-G says 0 before its first present: counted like 1.
        assert_eq!(quiet_step(5, 0), (6, false));
        // A generated frame shown starts the count anew, and it is said again later.
        assert_eq!(quiet_step(quiet, 3), (0, false));
        assert_eq!(quiet_step(QUIET_PRESENTS - 1, 1), (QUIET_PRESENTS, true));
        assert_eq!(quiet_step(u32::MAX, 1), (u32::MAX, false));
    }

    /// An RTX 5060 log: DLSS-G showed generated frames for twelve minutes,
    /// then none; the warning gave the RTX 20/30 unlocker's advice.
    #[test]
    fn a_generator_that_showed_frames_and_went_quiet_is_stopped_not_never_started() {
        assert_eq!(quiet_kind(QUIET_PRESENTS, false, true), Quiet::Stopped);
        assert_eq!(quiet_kind(u32::MAX, false, true), Quiet::Stopped);
        assert_eq!(quiet_kind(QUIET_PRESENTS - 1, false, true), Quiet::No);
        assert_eq!(quiet_kind(QUIET_PRESENTS, true, true), Quiet::No);
    }

    #[test]
    fn plugin_search_paths_includes_distinct_dlss_folder_second() {
        let sl = Path::new(r"C:\Vcrr\bin\streamline");
        let dlss = Path::new(r"C:\Vcrr\bin\dlss");
        let paths = plugin_search_paths(sl, Some(dlss));
        assert_eq!(paths.len(), 2);
        assert!(same_path(&paths[0], sl));
        assert!(same_path(&paths[1], dlss));
    }

    #[test]
    fn plugin_search_paths_deduplicates_same_folder_and_omits_none() {
        let sl = Path::new(r"C:\Vcrr\bin\streamline");
        let sl_variant = Path::new(r"c:/vcrr/bin/streamline/");
        assert_eq!(plugin_search_paths(sl, Some(sl_variant)).len(), 1);
        assert_eq!(plugin_search_paths(sl, None).len(), 1);
    }

    #[test]
    fn kept_limit_scales_with_swapchain_buffers_and_saturates() {
        assert_eq!(kept_limit(0), 2);
        assert_eq!(kept_limit(2), 4);
        assert_eq!(kept_limit(4), 6);
        assert_eq!(kept_limit(u32::MAX), (u32::MAX as usize).saturating_add(2));
    }

    #[test]
    fn suppresses_only_wine_rsync_dynamic_mfg_noise() {
        assert!(is_wine_rsync_mfg_noise(
            "[20-14-47][streamline][error][tid:612][3s:687ms:391us]rsync.cpp:660[setDynamicMFGParams] RSYNC: setDynamicMFGParams failed with status 1"
        ));
        assert!(!is_wine_rsync_mfg_noise(
            "generic.cpp:1408[setReflexSyncFG] NvAPI_D3D_SetReflexSync(...) failed error -3"
        ));
        assert!(!is_wine_rsync_mfg_noise(
            "sl.dlss_g: DLSS Frame Generation present failed"
        ));
    }
}
