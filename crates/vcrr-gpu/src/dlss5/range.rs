//! The model takes a picture as a screen shows it (0 to 1, gamma). The title's is scene light with no upper limit, so
//! here it is exposed and compressed for the model ([`Range::encode`]), and what the model changed goes back onto the
//! title's own picture as a ratio ([`Range::decode`]): what the model leaves alone stays exactly as it was, and
//! highlights keep their full range.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R32_TYPELESS, DXGI_SAMPLE_DESC};
use windows::core::{Interface, PCSTR, s};

use crate::host::HostList;
use crate::rrraw::uav_barrier;

const READ: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
const WRITE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
/// Views a frame, and frames before a slot is written again.
const RUN: u32 = 4;
const RUNS: u32 = 64;

const SOURCE: &str = r#"
#define RS "RootConstants(num32BitConstants=3, b0), DescriptorTable(UAV(u0, numDescriptors=4))"
cbuffer Set : register(b0) { uint2 size; uint restart; };
RWTexture2D<float4> picture : register(u0);
RWTexture2D<float4> given : register(u1);
RWTexture2D<float4> made : register(u2);
RWByteAddressBuffer light : register(u3);
groupshared float2 sums[64];

float3 clean(float3 c) { return clamp(isfinite(c) ? c : 0.0, 0.0, 65000.0); }

// The picture's mean brightness (of its logarithm, 48x48 points), followed slowly.
[RootSignature(RS)]
[numthreads(64, 1, 1)]
void meter(uint i : SV_GroupIndex) {
    float sum = 0.0;
    for (uint k = 0; k < 36; ++k) {
        uint n = k * 64 + i;
        float2 at = (float2(n % 48, n / 48) + 0.5) / 48.0;
        sum += log2(dot(clean(picture[uint2(at * size)].rgb), float3(0.2126, 0.7152, 0.0722)) + 1e-4);
    }
    sums[i] = sum;
    GroupMemoryBarrierWithGroupSync();
    if (i == 0) {
        float all = 0.0;
        for (uint j = 0; j < 64; ++j) all += sums[j].x;
        float now = 0.18 / exp2(all / 2304.0);
        float before = asfloat(light.Load(0));
        bool fresh = restart != 0 || !(before > 0.0) || !isfinite(before);
        light.Store(0, asuint(fresh ? now : lerp(before, now, 0.08)));
    }
}

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void encode(uint2 p : SV_DispatchThreadID) {
    if (any(p >= size)) return;
    float3 c = clean(picture[p].rgb) * asfloat(light.Load(0));
    given[p] = float4(pow(c / (1.0 + max(c.r, max(c.g, c.b))), 1.0 / 2.2), 1.0);
}

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void decode(uint2 p : SV_DispatchThreadID) {
    if (any(p >= size)) return;
    float4 c = picture[p];
    float3 was = pow(saturate(given[p].rgb), 2.2);
    float3 is = made[p].rgb;
    is = isfinite(is) ? pow(saturate(is), 2.2) : was;
    picture[p] = float4(clean(c.rgb) * clamp((is + 0.002) / (was + 0.002), 0.25, 4.0), c.a);
}
"#;

/// The passes, and the textures of one picture size.
pub(super) struct Range {
    size: [u32; 2],
    root: ID3D12RootSignature,
    meter: ID3D12PipelineState,
    encode: ID3D12PipelineState,
    decode: ID3D12PipelineState,
    views: ID3D12DescriptorHeap,
    /// The model's input and output, and the exposure followed. All rest in unordered access.
    pub(super) given: ID3D12Resource,
    pub(super) made: ID3D12Resource,
    light: ID3D12Resource,
    next: AtomicU32,
}

// SAFETY: free-threaded D3D12 objects; lists record their uses in the card's order.
unsafe impl Send for Range {}
// SAFETY: as above.
unsafe impl Sync for Range {}

fn describe(dimension: D3D12_RESOURCE_DIMENSION, size: [u32; 2]) -> D3D12_RESOURCE_DESC {
    let buffer = dimension == D3D12_RESOURCE_DIMENSION_BUFFER;
    D3D12_RESOURCE_DESC {
        Dimension: dimension,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: if buffer { Default::default() } else { DXGI_FORMAT_R16G16B16A16_FLOAT },
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: if buffer { D3D12_TEXTURE_LAYOUT_ROW_MAJOR } else { D3D12_TEXTURE_LAYOUT_UNKNOWN },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    }
}

impl Range {
    pub(super) fn new(device: &ID3D12Device, size: [u32; 2]) -> Result<Self, String> {
        let code = |entry: PCSTR| crate::host::compile(SOURCE, entry, s!("cs_5_1")).map_err(|e| e.to_string());
        let [meter, encode, decode] = [code(s!("meter"))?, code(s!("encode"))?, code(s!("decode"))?];
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let resource = |desc: D3D12_RESOURCE_DESC| {
            let state = if desc.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER { D3D12_RESOURCE_STATE_COMMON } else { WRITE };
            let mut made: Option<ID3D12Resource> = None;
            // SAFETY: a plain committed resource.
            unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made) }
                .map_err(|e| e.to_string())?;
            let made = made.ok_or("no resource")?;
            crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, &made);
            crate::residency::set_resource(device, &made, crate::residency::Priority::Critical);
            Ok::<_, String>(made)
        };
        // SAFETY: the bytecode outlives the calls; plain creations.
        unsafe {
            let root: ID3D12RootSignature = device.CreateRootSignature(0, &meter).map_err(|e| e.to_string())?;
            let stage = |code: &[u8]| {
                device
                    .CreateComputePipelineState::<ID3D12PipelineState>(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                        pRootSignature: std::mem::transmute_copy(&root),
                        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                        ..Default::default()
                    })
                    .map_err(|e| e.to_string())
            };
            let views = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                    NumDescriptors: RUN * RUNS,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
                .map_err(|e| e.to_string())?;
            Ok(Self {
                size,
                meter: stage(&meter)?,
                encode: stage(&encode)?,
                decode: stage(&decode)?,
                root,
                views,
                given: resource(describe(D3D12_RESOURCE_DIMENSION_TEXTURE2D, size))?,
                made: resource(describe(D3D12_RESOURCE_DIMENSION_TEXTURE2D, size))?,
                light: resource(describe(D3D12_RESOURCE_DIMENSION_BUFFER, [16, 1]))?,
                next: AtomicU32::new(0),
            })
        }
    }

    pub(super) fn fits(&self, size: [u32; 2]) -> bool {
        self.size == size
    }

    /// Sets the passes' heap, root and views; `picture` is in an unordered access layout.
    fn bind(&self, device: &ID3D12Device, l: &ID3D12GraphicsCommandList, picture: &ID3D12Resource, restart: bool) {
        let first = self.next.fetch_add(1, Relaxed) % RUNS * RUN;
        let bytes = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: DXGI_FORMAT_R32_TYPELESS,
            ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                Buffer: D3D12_BUFFER_UAV { NumElements: 4, Flags: D3D12_BUFFER_UAV_FLAG_RAW, ..Default::default() },
            },
        };
        let set = [self.size[0], self.size[1], u32::from(restart)];
        // SAFETY: live resources held by the list; slots of our own heap that no list in flight still reads.
        unsafe {
            let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            let cpu = self.views.GetCPUDescriptorHandleForHeapStart().ptr;
            let at = |k: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu + ((first + k) * step) as usize };
            device.CreateUnorderedAccessView(picture, None, None, at(0));
            device.CreateUnorderedAccessView(&self.given, None, None, at(1));
            device.CreateUnorderedAccessView(&self.made, None, None, at(2));
            device.CreateUnorderedAccessView(&self.light, None, Some(&bytes), at(3));
            l.SetDescriptorHeaps(&[Some(self.views.clone())]);
            l.SetComputeRootSignature(&self.root);
            l.SetComputeRoot32BitConstants(0, set.len() as u32, set.as_ptr().cast(), 0);
            let gpu = self.views.GetGPUDescriptorHandleForHeapStart().ptr + u64::from(first * step);
            l.SetComputeRootDescriptorTable(1, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: gpu });
        }
    }

    /// Writes the model's input from `picture` and leaves it readable.
    pub(super) fn encode(&self, device: &ID3D12Device, list: &HostList, picture: &ID3D12Resource, restart: bool) {
        let l = &list.list;
        self.bind(device, l, picture, restart);
        // SAFETY: an open list; the views were just set.
        unsafe {
            l.ResourceBarrier(&[uav_barrier(picture), uav_barrier(&self.light)]);
            l.SetPipelineState(&self.meter);
            l.Dispatch(1, 1, 1);
            l.ResourceBarrier(&[uav_barrier(&self.light)]);
            l.SetPipelineState(&self.encode);
            l.Dispatch(self.size[0].div_ceil(8), self.size[1].div_ceil(8), 1);
            l.ResourceBarrier(&[crate::host::transition(&self.given, WRITE, READ)]);
        }
    }

    /// Takes the model's input back from reading and, where the model `ran`, puts its changes onto `picture`.
    pub(super) fn decode(&self, device: &ID3D12Device, list: &HostList, picture: &ID3D12Resource, ran: bool) {
        let l = &list.list;
        // SAFETY: an open list; the views are set before the dispatch.
        unsafe {
            l.ResourceBarrier(&[crate::host::transition(&self.given, READ, WRITE), uav_barrier(&self.made)]);
            if ran {
                self.bind(device, l, picture, false);
                l.SetPipelineState(&self.decode);
                l.Dispatch(self.size[0].div_ceil(8), self.size[1].div_ceil(8), 1);
                l.ResourceBarrier(&[uav_barrier(picture)]);
            }
        }
    }

    pub(super) fn input(&self) -> *mut std::ffi::c_void {
        self.given.as_raw()
    }

    pub(super) fn output(&self) -> *mut std::ffi::c_void {
        self.made.as_raw()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pass_compiles() {
        for entry in [s!("meter"), s!("encode"), s!("decode")] {
            crate::host::compile(SOURCE, entry, s!("cs_5_1")).unwrap();
        }
    }
}
