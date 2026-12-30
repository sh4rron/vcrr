//! Intel's XeSS in the place of the engine's upscaler: it takes what DLSS takes, so the engine's description is read as for that ([`super::dlss`]).
//!
//! `libxess.dll` is Intel's (XeSS SDK, `xess.h`, `xess_d3d12.h`), from the folder `VCRR_XESS_PATH` names, `xess` beside the program, or the program's
//! own. It works on every card with shader model 6.4, and is loaded only when somebody chooses it. From VCRR's `crates/vcrr-gpu/src/xess.rs`
//! (GPL-3.0-or-later).
use std::ffi::{CStr, c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

const LIBRARY: &str = "libxess.dll";

/// `xess_d3d12_init_params_t`.
#[repr(C)]
struct Init {
    output: [u32; 2],
    quality: i32,
    flags: u32,
    nodes: [u32; 2],
    buffers: (*mut c_void, u64),
    textures: (*mut c_void, u64),
    pipelines: *mut c_void,
}

/// `xess_d3d12_execute_params_t`.
#[repr(C)]
struct Execute {
    color: *mut c_void,
    vectors: *mut c_void,
    depth: *mut c_void,
    exposure_texture: *mut c_void,
    mask: *mut c_void,
    output: *mut c_void,
    jitter: [f32; 2],
    exposure: f32,
    reset: u32,
    render: [u32; 2],
    /// Where in each texture its part begins.
    bases: [[u32; 2]; 6],
    heap: *mut c_void,
    heap_offset: u32,
}

const _: () = {
    assert!(size_of::<Init>() == 64 && std::mem::offset_of!(Init, buffers) == 24);
    assert!(size_of::<Execute>() == 136 && std::mem::offset_of!(Execute, render) == 64 && std::mem::offset_of!(Execute, heap) == 120);
};

// `xess_init_flags_t`.
const VECTORS_AT_OUTPUT: u32 = 1;
const DEPTH_INVERTED: u32 = 1 << 1;
const EXPOSURE_TEXTURE: u32 = 1 << 2;
const NOT_LIGHT: u32 = 1 << 6;
const VECTORS_JITTERED: u32 = 1 << 7;
const AUTO_EXPOSURE: u32 = 1 << 8;

struct Library {
    create: unsafe extern "C" fn(*mut c_void, *mut *mut c_void) -> i32,
    build: unsafe extern "C" fn(*mut c_void, *mut c_void, bool, u32) -> i32,
    init: unsafe extern "C" fn(*mut c_void, *const Init) -> i32,
    execute: unsafe extern "C" fn(*mut c_void, *mut c_void, *const Execute) -> i32,
    destroy: unsafe extern "C" fn(*mut c_void) -> i32,
    scale: unsafe extern "C" fn(*mut c_void, f32, f32) -> i32,
    exposure: unsafe extern "C" fn(*mut c_void, f32) -> i32,
    log: unsafe extern "C" fn(*mut c_void, i32, Option<unsafe extern "C" fn(*const c_char, i32)>) -> i32,
}

static XESS: OnceLock<Option<Library>> = OnceLock::new();
static VERSION: OnceLock<String> = OnceLock::new();

/// For the panels.
pub(super) fn version() -> Option<String> {
    VERSION.get().cloned()
}

/// Whether it is to be had. The first time this loads it.
pub(super) fn there() -> bool {
    let Some(card) = super::card::get() else { return false };
    XESS.get_or_init(|| match find().and_then(|file| Ok((load(&card.device, &file)?, file))) {
        Ok(((library, version), file)) => {
            tracing::info!("XeSS: ready ({version}, {})", file.display());
            let _ = VERSION.set(version);
            Some(library)
        }
        Err(why) => {
            tracing::warn!("XeSS: not to be had: {why}");
            None
        }
    })
    .is_some()
}

/// Where Intel's libraries may lie: in the folder `VCRR_XESS_PATH` names, in `xess` beside the program, or beside the program itself.
pub(super) fn folders() -> impl Iterator<Item = PathBuf> {
    let named = std::env::var("VCRR_XESS_PATH").ok().map(|p| p.trim().to_owned()).filter(|p| !p.is_empty()).map(PathBuf::from);
    let program = std::env::current_exe().ok().and_then(|exe| exe.parent().map(PathBuf::from));
    [named, crate::mods::beside("xess"), program].into_iter().flatten()
}

fn find() -> Result<PathBuf, String> {
    // (Of a folder somebody names no other is looked in.)
    let named = std::env::var("VCRR_XESS_PATH").is_ok_and(|p| !p.trim().is_empty());
    let file = folders().take(if named { 1 } else { 3 }).map(|f| f.join(LIBRARY)).find(|f| f.is_file());
    file.ok_or_else(|| format!("there is no {LIBRARY} in the folder xess beside the program, or in VCRR_XESS_PATH"))
}

fn load(device: &ID3D12Device, file: &Path) -> Result<(Library, String), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
    let wide: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a text with an end; the library stays.
    let module = unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
    if module.is_null() {
        return Err(format!("{} does not load", file.display()));
    }
    let export = |name: &CStr| {
        // SAFETY: as above.
        unsafe { GetProcAddress(module, name.as_ptr().cast()) }.map(|f| f as usize).ok_or_else(|| format!("{LIBRARY} has no {}", name.to_string_lossy()))
    };
    // SAFETY: the exports by their headers.
    let (library, version) = unsafe {
        let library = Library {
            create: std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *mut *mut c_void) -> i32>(export(c"xessD3D12CreateContext")?),
            build: std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *mut c_void, bool, u32) -> i32>(export(c"xessD3D12BuildPipelines")?),
            init: std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *const Init) -> i32>(export(c"xessD3D12Init")?),
            execute: std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *mut c_void, *const Execute) -> i32>(export(c"xessD3D12Execute")?),
            destroy: std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void) -> i32>(export(c"xessDestroyContext")?),
            scale: std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, f32, f32) -> i32>(export(c"xessSetVelocityScale")?),
            exposure: std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, f32) -> i32>(export(c"xessSetExposureMultiplier")?),
            log: std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, i32, Option<unsafe extern "C" fn(*const c_char, i32)>) -> i32>(export(c"xessSetLoggingCallback")?),
        };
        let mut version = [0u16; 4];
        let said = std::mem::transmute::<usize, unsafe extern "C" fn(*mut u16) -> i32>(export(c"xessGetVersion")?)(version.as_mut_ptr());
        (library, if said == 0 { format!("{}.{}.{}", version[0], version[1], version[2]) } else { "of no number".into() })
    };
    // (Whether the card and its driver will do is said when something is made.)
    let mut probe = std::ptr::null_mut();
    // SAFETY: a live device and a place for the answer; what was made goes back.
    unsafe {
        let said = (library.create)(device.as_raw(), &mut probe);
        if said < 0 || probe.is_null() {
            return Err(format!("{version} does not take this card ({})", name(said)));
        }
        (library.destroy)(probe);
    }
    Ok((library, version))
}

fn name(said: i32) -> String {
    let what = match said {
        2 => "the driver is old",
        -1 => "the card is not supported",
        -2 => "the driver is not supported",
        -3 => "it is not begun",
        -4 => "a wrong argument",
        -5 => "no memory on the card",
        -6 => "the card's device failed",
        -10 => "not supported",
        -11 => "a library does not load",
        -12 => "in the wrong order",
        _ => "",
    };
    format!("{said}{}{what}", if what.is_empty() { "" } else { ", " })
}

unsafe extern "C" fn log(text: *const c_char, level: i32) {
    static SAID: AtomicU64 = AtomicU64::new(0);
    if text.is_null() || SAID.fetch_add(1, Relaxed) >= 50 {
        return;
    }
    // SAFETY: a text with an end, there for the call.
    let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
    tracing::warn!("XeSS: the library says ({}): {}", if level >= 3 { "an error" } else { "a warning" }, text.trim_end());
}

/// Its mode for a picture that is to be so many times as wide: the nearest whose sizes hold it.
fn mode(times: f32) -> i32 {
    match times {
        t if t <= 1.01 => 106,
        t if t <= 1.51 => 104,
        t if t <= 1.71 => 103,
        t if t <= 2.01 => 102,
        t if t <= 2.31 => 101,
        _ => 100,
    }
}

/// Its marks for the engine's (`FFX_UPSCALE_ENABLE_*`).
fn marks(engine: u32, exposure: bool) -> u32 {
    let has = |bit: u32| engine & bit != 0;
    let exposure = exposure && !has(1 << 5);
    let all = [(!has(1), NOT_LIGHT), (has(1 << 1), VECTORS_AT_OUTPUT), (has(1 << 2), VECTORS_JITTERED), (has(1 << 3), DEPTH_INVERTED), (exposure, EXPOSURE_TEXTURE), (!exposure, AUTO_EXPOSURE)];
    all.into_iter().filter(|(on, _)| *on).map(|(_, bit)| bit).sum()
}

/// What the engine says of a picture; the textures it reads are at [`super::passes::Is::Read`], the last at [`super::passes::Is::Written`].
pub(super) struct Picture<'a> {
    pub(super) color: &'a ID3D12Resource,
    pub(super) depth: &'a ID3D12Resource,
    pub(super) vectors: &'a ID3D12Resource,
    pub(super) exposure: Option<&'a ID3D12Resource>,
    pub(super) out: &'a ID3D12Resource,
    pub(super) jitter: [f32; 2],
    pub(super) vectors_scale: [f32; 2],
    pub(super) before_exposure: f32,
    pub(super) render: [u32; 2],
    pub(super) output: [u32; 2],
    pub(super) reset: bool,
}

/// A context of the library's, for what the engine described.
pub(super) struct Context {
    handle: *mut c_void,
    flags: u32,
    most: [u32; 2],
    output: [u32; 2],
    /// Its marks, once it has begun.
    begun: Option<u32>,
    /// The last picture was made.
    went: bool,
}

// SAFETY: the library's name for something, used by one thread at a time (whoever holds the engine's contexts).
unsafe impl Send for Context {}

impl Drop for Context {
    /// (Only when the card is through with all it recorded.)
    fn drop(&mut self) {
        if let Some(Some(xess)) = XESS.get() {
            // SAFETY: made by the library, and nobody uses it any more.
            unsafe { (xess.destroy)(self.handle) };
        }
    }
}

impl Context {
    pub(super) fn new(device: &ID3D12Device, flags: u32, most: [u32; 2], output: [u32; 2]) -> Result<Context, String> {
        let xess = XESS.get().and_then(Option::as_ref).ok_or("it is not there")?;
        let mut handle = std::ptr::null_mut();
        // SAFETY: a live device, a place for the answer; a function that stays.
        let said = unsafe { (xess.create)(device.as_raw(), &mut handle) };
        if said < 0 || handle.is_null() {
            return Err(name(said));
        }
        let context = Context { handle, flags, most, output, begun: None, went: false };
        // (Its programs are made now, before a picture waits for them. Whether there is a texture with the exposure is only a guess here.)
        // SAFETY: as above; the context just made.
        let said = unsafe {
            (xess.log)(handle, 2, Some(log));
            (xess.build)(handle, std::ptr::null_mut(), true, marks(flags, true))
        };
        tracing::info!("XeSS: made for at most {most:?} to {output:?}, marks {flags:#x} ({})", name(said));
        Ok(context)
    }

    /// Records a picture.
    ///
    /// # Safety
    /// `list` is open and ours; what is named stays until the card is through with it.
    pub(super) unsafe fn record(&mut self, list: &ID3D12GraphicsCommandList7, p: &Picture) -> Result<(), String> {
        let went = std::mem::take(&mut self.went);
        let xess = XESS.get().and_then(Option::as_ref).ok_or("it is not there")?;
        if p.output != self.output || (0..2).any(|i| p.render[i] == 0 || p.render[i] > self.most[i]) {
            return Err(format!("{:?} to {:?} is not what it was made for", p.render, p.output));
        }
        let well = |what: &str, said: i32| if said < 0 { Err(format!("{what} ({})", name(said))) } else { Ok(()) };
        let marks = match self.begun {
            Some(marks) => marks,
            None => {
                let flags = marks(self.flags, p.exposure.is_some());
                let times = (0..2).map(|i| self.output[i] as f32 / self.most[i] as f32).fold(0.0, f32::max);
                let none = (std::ptr::null_mut(), 0);
                let init = Init { output: self.output, quality: mode(times), flags, nodes: [1; 2], buffers: none, textures: none, pipelines: std::ptr::null_mut() };
                // SAFETY: the library's context, parameters that live for the call.
                well("it does not begin", unsafe { (xess.init)(self.handle, &init) })?;
                *self.begun.insert(flags)
            }
        };
        let exposure = if marks & EXPOSURE_TEXTURE == 0 { std::ptr::null_mut() } else { p.exposure.ok_or("the texture with the exposure is not there")?.as_raw() };
        let picture = Execute {
            color: p.color.as_raw(),
            vectors: p.vectors.as_raw(),
            depth: p.depth.as_raw(),
            exposure_texture: exposure,
            mask: std::ptr::null_mut(),
            output: p.out.as_raw(),
            jitter: p.jitter,
            exposure: 1.0,
            reset: u32::from(p.reset || !went),
            render: p.render,
            bases: [[0; 2]; 6],
            heap: std::ptr::null_mut(),
            heap_offset: 0,
        };
        // SAFETY: as above, and the caller's.
        unsafe {
            well("how movement is counted", (xess.scale)(self.handle, p.vectors_scale[0], p.vectors_scale[1]))?;
            well("the exposure", (xess.exposure)(self.handle, 1.0 / p.before_exposure))?;
            well("the library refuses a picture", (xess.execute)(self.handle, list.as_raw(), &picture))?;
        }
        self.went = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::passes::{Is, texture, turn};
    use super::super::testgpu::Gpu;
    use super::*;
    use windows::Win32::Graphics::Dxgi::Common::*;

    #[test]
    fn a_mode_and_marks_are_those_of_the_engine_s_picture() {
        assert_eq!([1.0, 1.3, 1.5, 1.7, 2.0, 2.3, 3.0].map(mode), [106, 104, 104, 103, 102, 101, 100]);
        assert_eq!([marks(0b1001, true), marks(0b10_0001, true), marks(0b0110, false)], [DEPTH_INVERTED | EXPOSURE_TEXTURE, AUTO_EXPOSURE, NOT_LIGHT | VECTORS_AT_OUTPUT | VECTORS_JITTERED | AUTO_EXPOSURE]);
    }

    /// `VCRR_XESS_PATH`: the folder with Intel's file.
    #[test]
    #[ignore = "needs Intel's file"]
    fn the_library_makes_a_picture_in_every_mode() {
        let gpu = Gpu::get().expect("a card");
        let (library, version) = load(&gpu.device, &find().unwrap()).unwrap();
        println!("XeSS {version}");
        assert!(XESS.set(Some(library)).is_ok());
        let output = [3840, 2160];
        for render in [[3840, 2160], [2960, 1664], [2560, 1440], [2224, 1248], [1920, 1088], [1280, 720]] {
            let of = |size, format| texture(&gpu.device, size, format).unwrap();
            let reads = [of(render, DXGI_FORMAT_R16G16B16A16_FLOAT), of(render, DXGI_FORMAT_R32_FLOAT), of(render, DXGI_FORMAT_R16G16_FLOAT), of([1, 1], DXGI_FORMAT_R32_FLOAT)];
            let out = of(output, DXGI_FORMAT_R16G16B16A16_FLOAT);
            let mut context = Context::new(&gpu.device, 0b1001, render, output).unwrap();
            for _ in 0..2 {
                let mut done = Err(String::new());
                gpu.run(|l| {
                    reads.iter().for_each(|t| turn(l, t, Is::Home, Is::Read));
                    turn(l, &out, Is::Home, Is::Written);
                    let [color, depth, vectors, exposure] = reads.each_ref();
                    let picture = Picture {
                        color, depth, vectors, exposure: Some(exposure), out: &out,
                        jitter: [0.25, -0.25], vectors_scale: [1.0; 2], before_exposure: 1.0, render, output, reset: false,
                    };
                    // SAFETY: an open list; all live until it has run.
                    done = unsafe { context.record(l, &picture) };
                    turn(l, &out, Is::Written, Is::Home);
                    reads.iter().for_each(|t| turn(l, t, Is::Read, Is::Home));
                });
                done.unwrap();
            }
        }
    }
}
