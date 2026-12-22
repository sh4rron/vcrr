//! Raw reflections for Ray Reconstruction (the `reflection_filter` option off). With the
//! title's own reflection filters patched out before it runs (`apps/beer` `run.rs`), its
//! reflection programs trace on the full grid and its resolves store each pixel's own sample
//! (`vcrr_shader::emit::rr_raw`); Ray Reconstruction rebuilds the reflections from those.
//! Here: how many rays a frame traces, what the translated programs read for it
//! (`crate::draw` `host_word`), and the pass that keeps the reflections' brightness
//! ([`energy`]).

use std::ffi::CString;

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::PCSTR;

/// Logs a tracing event at most once per call site.
macro_rules! said_once {
    ($level:ident, $($arg:tt)+) => {{
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| tracing::$level!($($arg)+));
    }};
}

pub(crate) mod energy;

/// Whether the title runs with raw reflections: decided once, before it runs.
pub fn on() -> bool {
    vcrr_shader::emit::rr_raw()
}

/// Compiles an HLSL compute shader (`cs_5_1`) using the system compiler.
pub(super) fn compile_cs(source: &str, entry: &str) -> Result<Vec<u8>, String> {
    let name = CString::new(entry).map_err(|e| e.to_string())?;
    crate::host::compile(source, PCSTR(name.as_ptr().cast()), windows::core::s!("cs_5_1")).map_err(|e| e.to_string())
}

/// A UAV barrier for a single host resource.
pub(super) fn uav_barrier(resource: &ID3D12Resource) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                // SAFETY: non-owning pointer valid through the `ResourceBarrier` call.
                pResource: unsafe { std::mem::transmute_copy(resource) },
            }),
        },
    }
}

/// A live GPU buffer range bound as a raw `ByteAddressBuffer` SRV (`t` slot).
#[derive(Clone)]
pub(crate) struct BufferSlice {
    pub buffer: ID3D12Resource,
    pub offset: u64,
    pub size: u32,
}

/// Writes a raw `ByteAddressBuffer` SRV for `slice` (or a null raw buffer view when `None`).
pub(super) fn write_raw_buffer_srv(
    device: &ID3D12Device,
    slice: Option<&BufferSlice>,
    at: D3D12_CPU_DESCRIPTOR_HANDLE,
) {
    match slice {
        Some(slice) => {
            let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_TYPELESS,
                ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Buffer: D3D12_BUFFER_SRV {
                        FirstElement: slice.offset / 4,
                        NumElements: slice.size / 4,
                        Flags: D3D12_BUFFER_SRV_FLAG_RAW,
                        ..Default::default()
                    },
                },
            };
            crate::byteviews::srv(device, &slice.buffer, &desc, 4, at);
        }
        None => {
            let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_TYPELESS,
                ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Buffer: D3D12_BUFFER_SRV {
                        NumElements: 1,
                        Flags: D3D12_BUFFER_SRV_FLAG_RAW,
                        ..Default::default()
                    },
                },
            };
            // SAFETY: null raw buffer view into a slot of a heap of ours.
            unsafe { device.CreateShaderResourceView(None::<&ID3D12Resource>, Some(&desc), at) };
        }
    }
}

/// Frame counter read by the reflection programs' ray numbers (`USER_REFLECTION_FRAME`).
pub(crate) fn reflection_sample_frame() -> u32 {
    (crate::queue::presented() + 1) as u32
}

/// Rays a pixel, as the code the reflection programs read (`USER_REFLECTION_FRAME` dword 1):
/// bits 0..=2 the opaque layer, 4..=6 glass, 8..=10 water (`0` the title's own, `1..=4` a
/// fixed `1/4..4/4`, `5..=7` adaptive). Every pixel of every layer traces its ray (`4`):
/// the reduced counts showed artifacts where this path came from, and only the full count
/// was reported clean, so the title's reflections also run at Ultra with it
/// (`vcrr_hle::settings`).
pub(crate) fn reflection_keep_mask() -> u32 {
    0x444
}

/// What a traced opaque pixel is scaled by in [`energy`] for the rays left out: none are.
pub(crate) fn reflection_opaque_inv_rate() -> f32 {
    1.0
}
