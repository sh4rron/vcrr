//! Keeps DLLs beside the launcher out of its process.
//!
//! Game folders often hold third-party proxy DLLs such as `winmm.dll`,
//! `dxgi.dll`, `d3d12.dll`, or `version.dll`. Windows searches the executable's
//! own directory first, so loading one of those into `vcrr-launcher.exe` can
//! crash the launcher on startup. All static and dynamic system imports only
//! need `System32`.
//!
//! `build.rs` sets `/DEPENDENTLOADFLAG:0x800` for static imports before `main`.
//! [`restrict`] applies the same process-local limit to later loads by name
//! while leaving full-path loads (WebView2, drivers) and child `vcrr.exe`
//! processes untouched so game mods continue working.

#[cfg(windows)]
const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetDefaultDllDirectories(directory_flags: u32) -> i32;
}

/// Call first in `main`, before anything can load a DLL or spawn threads.
#[cfg(windows)]
pub(crate) fn restrict() {
    // SAFETY: documented process-local flag; unlike SetDllDirectoryW, child
    // processes (vcrr.exe) keep normal DLL search so game mods still load.
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn main_restricts_dll_search_first() {
        let source = include_str!("main.rs");
        let body = source.split_once("\nfn main() {").unwrap().1;
        let first: String = body
            .lines()
            .filter(|line| {
                let t = line.trim();
                !t.is_empty() && !t.starts_with("//")
            })
            .take(2)
            .collect();
        assert_eq!(
            first.split_whitespace().collect::<String>(),
            "#[cfg(windows)]dll_search::restrict();"
        );
    }
}
