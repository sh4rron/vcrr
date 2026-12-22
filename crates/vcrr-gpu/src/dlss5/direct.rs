//! DLSS 5 on RTX 40 cards. NVIDIA's NGX offers its signed model to RTX 50 cards only, so these run one known
//! rebuild of it ([`PIN`]) that the player supplies. It has no NVIDIA signature: it is taken by its SHA-256 alone,
//! kept open against changes from the check to the load, loaded by its full path and driven as an NGX core of its
//! own. NGX never gets its folder to search.

use std::cell::Cell;
use std::ffi::c_void;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use windows::core::Interface;
use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, HMODULE, SetLastError};
use windows_sys::Win32::System::Diagnostics::Debug::{IMAGE_DIRECTORY_ENTRY_IAT, IMAGE_NT_HEADERS64};
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleFileNameA, GetModuleFileNameW, GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

use crate::dlss::{CreateFeature, EvaluateFeature, NGX_VERSION_API, Ngx, Params, ReleaseFeature, export, result_text, succeeded};

/// The SHA-256 of the one file taken (model version 310.9.16); the launcher checks the same one.
const PIN: &str = "cdfa6c1ec784867182164c7836f324f087b5c9f374d0c9fe46f54999feabf3ed";
/// The first driver with the feature (610.88). On an older one the direct way can hang the card.
const DRIVER: u32 = 61088;

/// The checked file, open without write or delete sharing for the rest of the run.
pub(super) struct Checked {
    path: PathBuf,
    _open: File,
}

pub(super) fn check(path: &Path) -> Result<Checked, String> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let mut open = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .map_err(|e| format!("cannot open the model: {e}"))?;
    if hash(&mut open).map_err(|e| format!("cannot read the model: {e}"))? != PIN {
        return Err("the model is not the known RTX 40 file".to_owned());
    }
    Ok(Checked { path: path.to_owned(), _open: open })
}

fn hash(from: &mut impl std::io::Read) -> std::io::Result<String> {
    use sha2::Digest;
    let mut sum = sha2::Sha256::new();
    let mut part = vec![0u8; 1 << 20];
    loop {
        let n = from.read(&mut part)?;
        if n == 0 {
            return Ok(sum.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        sum.update(&part[..n]);
    }
}

/// Whether the driver is known, and new enough.
fn driver_allows(driver: Option<u32>) -> Result<(), String> {
    match driver {
        Some(v) if v >= DRIVER => Ok(()),
        Some(v) => Err(format!("NVIDIA driver {}.{:02} is too old, it needs 610.88 or newer", v / 100, v % 100)),
        None => Err("the NVIDIA driver's version is unknown".to_owned()),
    }
}

/// The library's own functions. It stays loaded and initialised for the rest of the run.
pub(super) struct Calls {
    pub(super) create: CreateFeature,
    pub(super) evaluate: EvaluateFeature,
    pub(super) release: ReleaseFeature,
}

type Init = unsafe extern "C" fn(u64, *const u16, *mut c_void, u32, *mut Params) -> u32;

/// The library, loaded and initialised at the first call, which is under the NGX lock.
pub(super) fn calls(file: &Checked, ngx: &Ngx, host: &crate::host::Host) -> Result<&'static Calls, String> {
    static CALLS: OnceLock<Result<Calls, String>> = OnceLock::new();
    CALLS.get_or_init(|| open(file, ngx, host)).as_ref().map_err(Clone::clone)
}

fn open(file: &Checked, ngx: &Ngx, host: &crate::host::Host) -> Result<Calls, String> {
    use std::os::windows::ffi::OsStrExt;
    driver_allows(host.nvidia_driver_version())?;
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let path = wide(file.path.as_os_str());
    // SAFETY: the full path of the checked file, still open; its own imports come from System32 only.
    let module = unsafe { LoadLibraryExW(path.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
    if module.is_null() {
        return Err(format!("the model did not load: {}", std::io::Error::last_os_error()));
    }
    let module_at = module as usize;
    // SAFETY: the D3D12 exports of the pinned file, whose types these are.
    let (init, calls) = unsafe {
        (
            std::mem::transmute::<usize, Init>(export(module_at, c"NVSDK_NGX_D3D12_Init_Ext")?),
            Calls {
                create: std::mem::transmute::<usize, CreateFeature>(export(module_at, c"NVSDK_NGX_D3D12_CreateFeature")?),
                evaluate: std::mem::transmute::<usize, EvaluateFeature>(export(
                    module_at,
                    c"NVSDK_NGX_D3D12_EvaluateFeature",
                )?),
                release: std::mem::transmute::<usize, ReleaseFeature>(export(module_at, c"NVSDK_NGX_D3D12_ReleaseFeature")?),
            },
        )
    };
    // SAFETY: the pinned module, just loaded and never unloaded.
    unsafe { name_the_core(module) }?;
    let mut caps = std::ptr::null_mut();
    // SAFETY: NGX's export writes the map's pointer.
    let result = unsafe { (ngx.capability)(&mut caps) };
    if !succeeded(result) || caps.is_null() {
        return Err(format!("no NGX capability map ({})", result_text(result)));
    }
    let data = wide(std::env::temp_dir().as_os_str());
    // SAFETY: a live device, a terminated path, and a map that is kept for the run.
    let result = as_core(|| unsafe { init(0x5643_5252, data.as_ptr(), host.device.as_raw(), NGX_VERSION_API, caps) });
    if !succeeded(result) {
        return Err(format!("the model did not start ({})", result_text(result)));
    }
    tracing::info!("DLSS 5 neural rendering: the RTX 40 model is loaded");
    Ok(calls)
}

thread_local! {
    static INSIDE: Cell<bool> = const { Cell::new(false) };
}

/// Runs a call into the library. It asks for the program's file name and works for NVIDIA's core only, so in such
/// a call, on its thread, the library (and nothing else in the process) is told `nvngx.dll`.
pub(super) fn as_core<T>(call: impl FnOnce() -> T) -> T {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            INSIDE.set(self.0);
        }
    }
    let _back = Back(INSIDE.replace(true));
    call()
}

fn asks_for_program(module: HMODULE) -> bool {
    // SAFETY: null asks for the program's own module; no reference is taken.
    INSIDE.get() && (module.is_null() || module == unsafe { GetModuleHandleW(std::ptr::null()) })
}

/// The name written as `GetModuleFileName` does: terminated, and cut with an error where it does not fit.
unsafe fn core_name<T: From<u8>>(to: *mut T, size: u32) -> u32 {
    const NAME: &[u8] = b"nvngx.dll";
    let fits = NAME.len().min((size as usize).saturating_sub(1));
    if !to.is_null() && size > 0 {
        for (i, &c) in NAME[..fits].iter().chain(&[0]).enumerate() {
            // SAFETY: the caller's buffer has `size` elements, more than `fits`.
            unsafe { to.add(i).write(T::from(c)) };
        }
        if fits == NAME.len() {
            return fits as u32;
        }
    }
    // SAFETY: sets this thread's last error.
    unsafe { SetLastError(ERROR_INSUFFICIENT_BUFFER) };
    size
}

unsafe extern "system" fn file_name_w(module: HMODULE, to: *mut u16, size: u32) -> u32 {
    // SAFETY: GetModuleFileNameW's own contract.
    unsafe { if asks_for_program(module) { core_name(to, size) } else { GetModuleFileNameW(module, to, size) } }
}

unsafe extern "system" fn file_name_a(module: HMODULE, to: *mut u8, size: u32) -> u32 {
    // SAFETY: GetModuleFileNameA's own contract.
    unsafe { if asks_for_program(module) { core_name(to, size) } else { GetModuleFileNameA(module, to, size) } }
}

/// Points the library's own imports of `GetModuleFileNameW/A` at the two functions above.
unsafe fn name_the_core(module: HMODULE) -> Result<(), String> {
    let base = module.cast::<u8>();
    // SAFETY: the loader mapped this 64-bit library's headers and filled its import table.
    let (start, count) = unsafe {
        let nt = base.add(base.add(0x3c).cast::<u32>().read_unaligned() as usize).cast::<IMAGE_NT_HEADERS64>().read_unaligned();
        let table = nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IAT as usize];
        (base.add(table.VirtualAddress as usize).cast::<usize>(), table.Size as usize / size_of::<usize>())
    };
    // SAFETY: kernel32 is always loaded.
    let kernel = unsafe { GetModuleHandleW(windows_sys::w!("kernel32.dll")) };
    for (name, ours) in [
        (c"GetModuleFileNameW", file_name_w as *const () as usize),
        (c"GetModuleFileNameA", file_name_a as *const () as usize),
    ] {
        // SAFETY: a live module and a terminated name.
        let theirs = unsafe { GetProcAddress(kernel, name.as_ptr().cast()) }.map_or(0, |f| f as usize);
        let mut found = false;
        for i in 0..count {
            // SAFETY: within the import table; nothing calls into the library yet.
            unsafe {
                let slot = start.add(i);
                if theirs == 0 || slot.read() != theirs {
                    continue;
                }
                let mut before = 0;
                if VirtualProtect(slot.cast(), size_of::<usize>(), PAGE_READWRITE, &mut before) == 0 {
                    return Err("the model's imports cannot be set".to_owned());
                }
                slot.write(ours);
                VirtualProtect(slot.cast(), size_of::<usize>(), before, &mut before);
            }
            found = true;
        }
        if !found {
            return Err(format!("the model does not import {}", name.to_string_lossy()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_with_another_hash_is_refused() {
        let path = std::env::temp_dir().join(format!("vcrr-dlss5-pin-{}.dll", std::process::id()));
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(hash(&mut &b"abc"[..]).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(check(&path).is_err_and(|e| e.contains("not the known")));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn an_old_or_unknown_driver_never_reaches_the_card() {
        assert!(driver_allows(Some(61088)).is_ok());
        assert!(driver_allows(Some(61087)).is_err() && driver_allows(None).is_err());
    }

    #[test]
    fn only_a_call_into_the_library_sees_the_cores_name() {
        let mut to = [1u16; 64];
        // SAFETY: a buffer of the size given.
        let ask = |to: &mut [u16]| unsafe { file_name_w(std::ptr::null_mut(), to.as_mut_ptr(), to.len() as u32) };
        ask(&mut to);
        assert_ne!(&to[..9], "nvngx.dll".encode_utf16().collect::<Vec<_>>());
        assert_eq!(as_core(|| ask(&mut to)), 9);
        assert_eq!(&to[..10], "nvngx.dll\0".encode_utf16().collect::<Vec<_>>());
        assert_eq!(as_core(|| ask(&mut to[..4])), 4);
        assert_eq!(&to[..4], "nvn\0".encode_utf16().collect::<Vec<_>>());
        assert!(!INSIDE.get());
    }
}
