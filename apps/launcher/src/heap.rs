//! NVIDIA's shader heap for `vcrr.exe` (driver setting 0x001ABC0F): without 2048 MiB the game
//! can run out of shader heap and lose the device (0x887A0005). `vcrr nv-profile` reads it (no
//! rights needed) and `vcrr nv-profile --mb 2048` writes it, which needs an administrator, so the
//! launcher starts that one through Windows' "run as administrator" prompt. The rules for its
//! answer are `Confirm-ShaderHeap`'s in `package/bin/options.ps1`.

use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Heap {
    /// 2048 MiB or larger: nothing to do.
    Set,
    /// Below 2048 MiB (the driver's 512 MiB default or an older 1024 MiB setting): needs setting once.
    Needed,
    /// No NVIDIA driver on this PC: does not apply.
    NotNvidia,
    /// `vcrr.exe` could not be asked.
    Unknown,
}

/// Minimum NVIDIA shader heap size considered sufficient, in MiB (`0x80000000`).
const MIN_HEAP_MIB: u32 = 2048;

/// What `vcrr nv-profile` said (its stdout and stderr together).
/// When multiple executables are checked (e.g. `vcrr.exe` and `vcrr-game.exe`),
/// every reported line must have at least [`MIN_HEAP_MIB`] for [`Heap::Set`].
pub fn parse(status: &str) -> Heap {
    if status.contains("not an NVIDIA") || status.contains("no NVIDIA") {
        return Heap::NotNvidia;
    }
    let mut saw_heap = false;
    for line in status.lines() {
        let Some(after) = line.split("shader heap ").nth(1) else {
            if line.contains("shader heap") {
                return Heap::Needed;
            }
            continue;
        };
        saw_heap = true;
        let ok = after
            .split_whitespace()
            .next()
            .and_then(|tok| tok.parse::<u32>().ok())
            .is_some_and(|mib| mib >= MIN_HEAP_MIB);
        if !ok {
            return Heap::Needed;
        }
    }
    if saw_heap { Heap::Set } else { Heap::Unknown }
}

/// How a "run as administrator" start ended.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Elevated {
    Done { code: u32 },
    /// The player chose No on Windows' prompt (ERROR_CANCELLED: "The operation was canceled by
    /// the user").
    Declined,
    Failed { error: String },
}

/// Runs `program args` as administrator (Windows asks first) without a window and waits for it.
#[cfg(windows)]
pub fn run_elevated(program: &std::path::Path, args: &str, dir: &std::path::Path) -> Elevated {
    use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED};
    use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
    use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use windows::core::{HSTRING, PCWSTR, w};

    let file = HSTRING::from(program.as_os_str());
    let params = HSTRING::from(args);
    let folder = HSTRING::from(dir.as_os_str());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        lpDirectory: PCWSTR(folder.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: the strings outlive the call; the process handle it returns is closed below.
    unsafe {
        if let Err(e) = ShellExecuteExW(&mut info) {
            if e.code() == ERROR_CANCELLED.to_hresult() {
                return Elevated::Declined;
            }
            return Elevated::Failed { error: e.message().to_string() };
        }
        if info.hProcess.is_invalid() {
            return Elevated::Failed { error: "no process".into() };
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 0u32;
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        Elevated::Done { code }
    }
}

#[cfg(not(windows))]
pub fn run_elevated(_program: &std::path::Path, _args: &str, _dir: &std::path::Path) -> Elevated {
    Elevated::Failed { error: "Windows only".into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nv_profile() {
        assert_eq!(parse("vcrr.exe: profile \"Vcrr (shader heap)\", matched application \"vcrr.exe\" (lookup \"vcrr.exe\"), shader heap 2048 MiB (0x80000000)"), Heap::Set);
        assert_eq!(parse("vcrr.exe: profile \"Vcrr (shader heap)\", matched application \"vcrr.exe\" (lookup \"vcrr.exe\"), shader heap 3072 MiB (0xC0000000)"), Heap::Set);
        assert_eq!(parse("vcrr.exe: profile \"Vcrr (shader heap)\", matched application \"vcrr.exe\" (lookup \"vcrr.exe\"), shader heap 4096 MiB (0x100000000)"), Heap::Set);
        assert_eq!(parse("vcrr.exe: profile \"Vcrr (shader heap)\", matched application \"vcrr.exe\" (lookup \"vcrr.exe\"), shader heap 1024 MiB (0x40000000)"), Heap::Needed);
        assert_eq!(parse("vcrr.exe: in no profile, shader heap not set (the driver's 512 MiB); lookup \"vcrr.exe\""), Heap::Needed);
        assert_eq!(
            parse("vcrr.exe: profile \"VCRR (shader heap)\", shader heap 2048 MiB (0x80000000)\nvcrr-game.exe: shader heap not set (the driver's 512 MiB)"),
            Heap::Needed
        );
        assert_eq!(
            parse("vcrr.exe: profile \"VCRR (shader heap)\", shader heap 2048 MiB (0x80000000)\nvcrr-game.exe: profile \"VCRR (shader heap)\", shader heap 2048 MiB (0x80000000)"),
            Heap::Set
        );
        assert_eq!(parse("Error: nvapi64.dll is not on this PC: no NVIDIA driver, nothing to do"), Heap::NotNvidia);
        assert_eq!(parse(""), Heap::Unknown);
    }
}
