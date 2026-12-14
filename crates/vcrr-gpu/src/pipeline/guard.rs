//! AMD shader compiler guard: on a native Windows AMD host, the D3D12 call
//! that compiles a title pipeline runs inside a C SEH frame
//! (`d3d12ma/seh_guard.c`). A near-null read fault inside `amdxc64.dll`
//! (seen as `amdxc64.dll+0x861b9f` on RX 9070 / 9070 XT) then becomes a
//! refused pipeline (`E_FAIL`) instead of a crash of the whole game: the
//! draws that need that pipeline are skipped, as for any refused pipeline.
//!
//! Ported from VODKA v0.7.2 (`crates/larp-gpu/src/pipeline/compiler_guard.rs`),
//! itself from iceboerg00/larp-amd `fdfe2bd` via VGLALALA/vodka-rdna
//! `bbd26617` (all GPL-3.0). Off on NVIDIA, Intel and under Wine (where a
//! fault never comes from `amdxc64.dll`): there each call goes straight to
//! the device, exactly as before.

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Result;

/// Whether the guard wraps the create calls of this process.
fn enabled() -> bool {
    policy(crate::host::host_is_amd(), crate::host::on_wine())
}

fn policy(amd: bool, wine: bool) -> bool {
    amd && !wine
}

/// `CreateComputePipelineState`, guarded on AMD.
///
/// # Safety
/// `desc` and everything it points at are live for the call.
pub(crate) unsafe fn compute(
    device: &ID3D12Device,
    desc: &D3D12_COMPUTE_PIPELINE_STATE_DESC,
) -> Result<ID3D12PipelineState> {
    #[cfg(all(windows, target_env = "msvc", target_arch = "x86_64"))]
    if enabled() {
        // SAFETY: the caller's preconditions.
        return unsafe { native::compute(device, desc) };
    }
    // SAFETY: the caller's preconditions.
    unsafe { device.CreateComputePipelineState(desc) }
}

/// `CreateGraphicsPipelineState`, guarded on AMD.
///
/// # Safety
/// `desc` and everything it points at are live for the call.
pub(crate) unsafe fn graphics(
    device: &ID3D12Device,
    desc: &D3D12_GRAPHICS_PIPELINE_STATE_DESC,
) -> Result<ID3D12PipelineState> {
    #[cfg(all(windows, target_env = "msvc", target_arch = "x86_64"))]
    if enabled() {
        // SAFETY: the caller's preconditions.
        return unsafe { native::graphics(device, desc) };
    }
    // SAFETY: the caller's preconditions.
    unsafe { device.CreateGraphicsPipelineState(desc) }
}

/// `ID3D12Device2::CreatePipelineState` (pipeline state streams), guarded on AMD.
///
/// # Safety
/// `desc` and the stream it points at are live for the call.
pub(crate) unsafe fn stream(
    device: &ID3D12Device2,
    desc: &D3D12_PIPELINE_STATE_STREAM_DESC,
) -> Result<ID3D12PipelineState> {
    #[cfg(all(windows, target_env = "msvc", target_arch = "x86_64"))]
    if enabled() {
        // SAFETY: the caller's preconditions.
        return unsafe { native::stream(device, desc) };
    }
    // SAFETY: the caller's preconditions.
    unsafe { device.CreatePipelineState(desc) }
}

#[cfg(all(windows, target_env = "msvc", target_arch = "x86_64"))]
mod native {
    use std::ffi::c_void;

    use windows::Win32::Graphics::Direct3D12::*;
    use windows::core::{GUID, HRESULT, Interface, Result, Type};

    #[repr(C)]
    #[derive(Default)]
    pub(super) struct Fault {
        pub(super) instruction: usize,
        pub(super) module_base: usize,
        pub(super) read_address: usize,
    }

    unsafe extern "C" {
        fn vcrr_guard_compute(
            device: *mut c_void,
            desc: *const D3D12_COMPUTE_PIPELINE_STATE_DESC,
            iid: *const GUID,
            out: *mut *mut c_void,
            fault: *mut Fault,
        ) -> HRESULT;
        fn vcrr_guard_graphics(
            device: *mut c_void,
            desc: *const D3D12_GRAPHICS_PIPELINE_STATE_DESC,
            iid: *const GUID,
            out: *mut *mut c_void,
            fault: *mut Fault,
        ) -> HRESULT;
        fn vcrr_guard_stream(
            device: *mut c_void,
            desc: *const D3D12_PIPELINE_STATE_STREAM_DESC,
            iid: *const GUID,
            out: *mut *mut c_void,
            fault: *mut Fault,
        ) -> HRESULT;
    }

    pub(super) unsafe fn compute(
        device: &ID3D12Device,
        desc: &D3D12_COMPUTE_PIPELINE_STATE_DESC,
    ) -> Result<ID3D12PipelineState> {
        let (mut fault, mut out) = (Fault::default(), std::ptr::null_mut());
        // SAFETY: the descriptor matches the method; the shim makes one
        // synchronous call and never calls back into Rust.
        let hr = unsafe { vcrr_guard_compute(device.as_raw(), desc, &ID3D12PipelineState::IID, &mut out, &mut fault) };
        report(&fault, "compute");
        // SAFETY: the call asked for ID3D12PipelineState.
        unsafe { finish(hr, out) }
    }

    pub(super) unsafe fn graphics(
        device: &ID3D12Device,
        desc: &D3D12_GRAPHICS_PIPELINE_STATE_DESC,
    ) -> Result<ID3D12PipelineState> {
        let (mut fault, mut out) = (Fault::default(), std::ptr::null_mut());
        // SAFETY: as in `compute`.
        let hr = unsafe { vcrr_guard_graphics(device.as_raw(), desc, &ID3D12PipelineState::IID, &mut out, &mut fault) };
        report(&fault, "graphics");
        // SAFETY: the call asked for ID3D12PipelineState.
        unsafe { finish(hr, out) }
    }

    pub(super) unsafe fn stream(
        device: &ID3D12Device2,
        desc: &D3D12_PIPELINE_STATE_STREAM_DESC,
    ) -> Result<ID3D12PipelineState> {
        let (mut fault, mut out) = (Fault::default(), std::ptr::null_mut());
        // SAFETY: as in `compute`.
        let hr = unsafe { vcrr_guard_stream(device.as_raw(), desc, &ID3D12PipelineState::IID, &mut out, &mut fault) };
        report(&fault, "stream");
        // SAFETY: the call asked for ID3D12PipelineState.
        unsafe { finish(hr, out) }
    }

    fn report(fault: &Fault, kind: &str) {
        if fault.module_base == 0 {
            return;
        }
        tracing::error!(
            kind,
            pipeline = %super::super::blobs::label_now(),
            at = %format_args!("amdxc64.dll+{:#x}", fault.instruction - fault.module_base),
            read = %format_args!("{:#x}", fault.read_address),
            "host pipeline: AMD shader compiler fault caught (0xc0000005), the pipeline is refused instead of \
             crashing the game; draws that need it are skipped"
        );
    }

    /// The exact HRESULT on failure; ownership of the interface only on success.
    pub(super) unsafe fn finish(hr: HRESULT, out: *mut c_void) -> Result<ID3D12PipelineState> {
        hr.ok()?;
        // SAFETY: a successful call returned the requested interface.
        unsafe { ID3D12PipelineState::from_abi(out) }
    }

    #[cfg(test)]
    mod tests {
        use windows_sys::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, HMODULE};
        use windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_RECORD;
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

        use super::{Fault, finish};

        #[test]
        fn compiler_guard_keeps_a_failed_hresult_without_a_pipeline() {
            use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, E_OUTOFMEMORY};
            for hr in [E_FAIL, E_INVALIDARG, E_OUTOFMEMORY] {
                // SAFETY: a failure needs no output interface.
                let result = unsafe { finish(hr, std::ptr::null_mut()) };
                assert_eq!(result.unwrap_err().code(), hr);
            }
        }

        #[test]
        fn compiler_guard_only_takes_near_null_reads_in_the_compiler_image() {
            unsafe extern "C" {
                fn vcrr_compiler_filter(record: *const EXCEPTION_RECORD, compiler: HMODULE, fault: *mut Fault) -> i32;
            }
            // The test executable stands in for the compiler's image: no real
            // fault, driver or device is needed.
            // SAFETY: a plain lookup of this process's own module.
            let image = unsafe { GetModuleHandleW(std::ptr::null()) };
            assert!(!image.is_null());
            let accepts_with = |r: &EXCEPTION_RECORD, module| {
                let mut fault = Fault::default();
                // SAFETY: the filter only reads a live synthetic record.
                let hit = unsafe { vcrr_compiler_filter(r, module, &mut fault) == 1 };
                (hit, fault)
            };
            let accepts = |r: &EXCEPTION_RECORD, module| accepts_with(r, module).0;
            // SAFETY: integral fields and pointers only.
            let mut r: EXCEPTION_RECORD = unsafe { std::mem::zeroed() };
            r.ExceptionCode = EXCEPTION_ACCESS_VIOLATION;
            r.ExceptionAddress = image.cast();
            r.NumberParameters = 2;
            r.ExceptionInformation[1] = 8;
            let (hit, fault) = accepts_with(&r, image);
            assert!(hit);
            assert_eq!(fault.instruction, image as usize);
            assert_eq!(fault.module_base, image as usize);
            assert_eq!(fault.read_address, 8);
            assert!(!accepts(&r, std::ptr::null_mut()));
            // SAFETY: ntdll is always loaded.
            let other = unsafe { GetModuleHandleW(windows::core::w!("ntdll.dll").as_ptr()) };
            assert!(!other.is_null() && other != image);
            assert!(!accepts(&r, other));
            for op in [1, 8] {
                r.ExceptionInformation[0] = op;
                assert!(!accepts(&r, image), "write or execute fault {op}");
            }
            r.ExceptionInformation[0] = 0;
            r.ExceptionInformation[1] = 0xffff;
            assert!(accepts(&r, image), "near-null read boundary");
            r.ExceptionInformation[1] = 0x10000;
            assert!(!accepts(&r, image), "a read far from null");
            r.ExceptionInformation[1] = 8;
            r.ExceptionFlags = 1;
            assert!(!accepts(&r, image), "noncontinuable");
            r.ExceptionFlags = 0;
            r.NumberParameters = 1;
            assert!(!accepts(&r, image));
            r.NumberParameters = 2;
            r.ExceptionCode = 0xe06d7363u32 as i32; // an MSVC C++ exception
            assert!(!accepts(&r, image));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::policy;

    #[test]
    fn compiler_guard_only_on_native_amd() {
        assert!(policy(true, false));
        assert!(!policy(false, false));
        assert!(!policy(true, true));
        assert!(!policy(false, true));
    }
}
