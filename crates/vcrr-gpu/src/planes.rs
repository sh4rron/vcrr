//! The display planes of a present, drawn into the window's back buffer.
//!
//! The title hands the display one or two planes with each present
//! (`frame_end`): its back buffer, and, where its video settings ask for a
//! user interface of its own size (its Series S preset does), a second
//! back buffer that its HUD phase draws the whole interface into: start
//! screen, menus, map, HUD (`pass_rphase_hud_postfx_q`; with one plane it
//! draws the interface into a target of its own and lays that over its
//! back buffer itself). Each plane covers the whole screen (the placement
//! it passes is the constant 0, 0, 1, 1) whatever its size, and the
//! console's display lays them over each other.
//!
//! Here the window's back buffer is the screen: every plane is drawn over
//! all of it, stretched if it is of another size, the base plane as it is
//! and each other one, in the order the title gives them, blended over what
//! is there by its alpha. The blend takes the plane's colours as already
//! weighted by its alpha (one, one minus alpha): that is what blending
//! interface elements into a cleared target leaves in it.
//!
//! The base is the first plane, except under an HDR output mode with two
//! planes: there `frame_end` gives the interface first (sRGB, 8 bits) and
//! the scene second (HDR10 colour space, 10 bits), and the scene is the
//! base, the interface blended over it (`queue::base_plane`).
//!
//! Not read in the title: the blend its own one-plane path uses for the
//! same picture.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

const SOURCE: &str = r#"
Texture2D<float4> plane : register(t0);
// The picture below, where both are drawn at once (`both`): of the size it is drawn in.
Texture2D<float4> under : register(t1);
SamplerState stretch : register(s0);
cbuffer Params : register(b0) {
    float exposure_mul;
    float paper_white_nits;
    uint flags;
    // The part of the output's width a 16:9 interface covers, in the middle; 1 all of it.
    float stage;
};
struct Corner {
    float4 at : SV_Position;
    float2 uv : TEXCOORD0;
    // The columns of a 16:9 HUD left of which it goes to the output's left edge, and right of which to the right one;
    // negative: that side stays in the middle.
    nointerpolation float2 cut : CUT;
};
// Column `x` of the interface holds nothing but one shade of a fade, top to bottom (each fetch covers two rows).
bool plain(float x, float height) {
    float shade = plane.SampleLevel(stretch, float2(x, 1.0 / height), 0.0).a;
    for (float row = 1.0; row < height; row += 2.0) {
        float4 t = plane.SampleLevel(stretch, float2(x, row / height), 0.0);
        if (max(t.r, max(t.g, t.b)) > 0.008 || abs(t.a - shade) > 0.008) {
            return false;
        }
    }
    return true;
}
// The plain column nearest a quarter in from the left (`left`) or the right edge, so that nothing is cut in two: the
// map, the bars and the hints are left of it, the money and the phone right, the subtitles between. None in a menu,
// the map or a full-screen picture.
float cut(bool left) {
    float w, h;
    plane.GetDimensions(w, h);
    for (int i = 0; i < 44; ++i) {
        float x = 0.25 + ((i & 1) != 0 ? (i + 1) / 2 : -(i / 2)) / 128.0;
        if (x < 0.19) {
            continue;
        }
        x = round((left ? x : 1.0 - x) * w) / w;
        if (plain(x, h)) {
            return x;
        }
    }
    return -1.0;
}
Corner corner(uint i : SV_VertexID) {
    Corner c;
    c.cut = -1.0;
    [branch] if ((flags & 4u) != 0u && stage < 1.0) {
        c.cut = float2(cut(true), cut(false));
    }
    c.uv = float2(float(i & 1), float(i >> 1)) * 2.0;
    c.at = float4(c.uv.x * 2.0 - 1.0, 1.0 - c.uv.y * 2.0, 0.0, 1.0);
    return c;
}
float3 pq_to_linear(float3 pq) {
    float3 p = pow(max(pq, 0.0), 1.0 / 78.84375);
    float3 num = max(p - 0.8359375, 0.0);
    float3 den = max(18.8515625 - 18.6875 * p, 1e-6);
    return pow(num / den, 1.0 / 0.1593017578125) * 10000.0;
}
float3 linear_to_pq(float3 nits) {
    float3 y = saturate(nits / 10000.0);
    float3 p = pow(y, 0.1593017578125);
    return pow((0.8359375 + 18.8515625 * p) / (1.0 + 18.6875 * p), 78.84375);
}
// Area-filter fetch: bilinear when upscaling/1:1, exact texel-coverage box
// integral when downscaling (e.g. 3840x2160 HUD plane over 1440p/1080p) so thin UI text never shimmers.
float4 fetch(Texture2D<float4> t, float2 uv, float2 step) {
    uint w, h;
    t.GetDimensions(w, h);
    float2 size = float2(w, h);
    step *= size;
    [branch] if (step.x <= 1.01 && step.y <= 1.01) {
        return t.SampleLevel(stretch, uv, 0.0);
    }
    float2 lo = uv * size - 0.5 * step;
    float2 hi = lo + step;
    int2 first = int2(floor(lo));
    int2 last = min(int2(ceil(hi)) - 1, first + 7);
    int2 most = int2(w, h) - 1;
    float4 sum = 0.0;
    float total = 0.0;
    [loop] for (int y = first.y; y <= last.y; ++y) {
        float wy = max(min(hi.y, y + 1.0) - max(lo.y, float(y)), 0.0);
        [loop] for (int x = first.x; x <= last.x; ++x) {
            float wx = max(min(hi.x, x + 1.0) - max(lo.x, float(x)), 0.0);
            float k = wx * wy;
            sum += k * t.Load(int3(clamp(int2(x, y), int2(0, 0), most), 0));
            total += k;
        }
    }
    return sum / max(total, 1e-6);
}
// Beside a 16:9 interface on a wider output: as dark as its edge column is all the way down, so a fade, a dimmed
// background and a full-screen picture go on to the sides, and the HUD, whose edge is clear, leaves them alone.
float4 beside(float x) {
    float dark = 1.0;
    for (uint i = 0; i < 16; ++i) {
        dark = min(dark, plane.SampleLevel(stretch, float2(saturate(x), (i + 0.5) / 16.0), 0.0).a);
    }
    return float4(0.0, 0.0, 0.0, saturate(dark));
}
float4 shade(Corner c) {
    float2 uv = float2((c.uv.x - 0.5) / stage + 0.5, c.uv.y);
    if (c.cut.x > 0.0) {
        float at = c.uv.x / stage;
        uv.x = at < c.cut.x ? at : max(uv.x, c.cut.x);
    }
    if (c.cut.y > 0.0) {
        float at = 1.0 - (1.0 - c.uv.x) / stage;
        uv.x = at > c.cut.y ? at : min(uv.x, c.cut.y);
    }
    float4 col = fetch(plane, uv, float2(abs(ddx(c.uv.x)) / stage, abs(ddy(c.uv.y))));
    if (uv.x < 0.0 || uv.x > 1.0) {
        return beside(uv.x);
    }
    // flags & 2: SDR UI plane over HDR10 PQ back buffer (un-premultiply before sRGB->PQ, then re-premultiply)
    if ((flags & 2u) != 0u) {
        float alpha = saturate(col.a);
        float3 straight = col.rgb / max(alpha, 1e-4);
        float3 lin709 = pow(saturate(straight), 2.2);
        float3 lin2020 = float3(
            0.6274039 * lin709.r + 0.3292830 * lin709.g + 0.0433131 * lin709.b,
            0.0690973 * lin709.r + 0.9195404 * lin709.g + 0.0113623 * lin709.b,
            0.0163914 * lin709.r + 0.0880133 * lin709.g + 0.8955953 * lin709.b
        );
        col.rgb = linear_to_pq(lin2020 * paper_white_nits) * alpha;
        col.a = alpha;
        return col;
    }
    if (exposure_mul != 1.0) {
        if ((flags & 1u) != 0u) {
            col.rgb = linear_to_pq(pq_to_linear(col.rgb) * exposure_mul);
        } else {
            float3 lin = pow(max(col.rgb, 0.0), 2.2) * exposure_mul;
            col.rgb = pow(saturate(lin), 1.0 / 2.2);
        }
    }
    return col;
}
float4 texel(Corner c) : SV_Target {
    float4 col = shade(c);
    // flags & 8: blended over the picture, which a texel of all zeros leaves as it is. Most of a HUD's plane is that,
    // and a pixel left out here is neither read back nor written again.
    if ((flags & 8u) != 0u && !any(col)) {
        discard;
    }
    return col;
}
// The interface over the picture in one draw: what `texel` blended over a copy of the picture comes to, with the output
// written once and never read.
float4 both(Corner c) : SV_Target {
    float4 col = shade(c);
    float2 size;
    under.GetDimensions(size.x, size.y);
    float4 below = under.Load(int3(int2(c.uv * size), 0));
    return col + below * (1.0 - col.a);
}
"#;

/// Live exposure offset in EV (`VCRR_EXPOSURE`, -2.0 to +2.0, 0.0 = off), stored as f32 bits.
static EXPOSURE_EV: AtomicU32 = AtomicU32::new(0);

/// Sets the live exposure offset in EV (clamped to `-2.0..=2.0`, 0.0 = off).
pub fn ask_exposure(ev: f64) {
    let clamped = if ev.is_finite() { (ev as f32).clamp(-2.0, 2.0) } else { 0.0 };
    EXPOSURE_EV.store(clamped.to_bits(), Ordering::Relaxed);
}

/// Current exposure offset in EV.
pub fn exposure_ev() -> f32 {
    f32::from_bits(EXPOSURE_EV.load(Ordering::Relaxed))
}

/// Whether a non-zero exposure offset is currently active.
pub(crate) fn exposure_active() -> bool {
    exposure_ev().abs() > 1e-4
}

/// Status string for the F10 settings menu.
pub fn exposure_status() -> String {
    let ev = exposure_ev();
    if ev.abs() <= 1e-4 {
        String::new()
    } else {
        let sign_ev = format!("{ev:+.2}");
        let mul = format!("{:.2}", ev.exp2());
        vcrr_core::i18n::format("status.exposure_active", &[&sign_ev, &mul])
    }
}

/// A flag of the pass: the HUD of an output wider than 16:9 goes to its edges (`cut` in [`SOURCE`]).
const EDGES: u32 = 4;
/// Flag of a plane blended over the picture: texels of all zeros are left out.
const OVER: u32 = 8;

/// Views of planes, in a heap of ours used as a ring: a view lasts until
/// its list has run, and a present records two ([`PER_DRAW`]) for each
/// plane it draws.
const VIEWS: u32 = 128;
/// The views of a draw: the plane and, drawn at once with it, the picture.
const PER_DRAW: u32 = 2;

/// Where the picture stands in the back buffer, both as `[width, height]`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Stage {
    pub(crate) back: [u32; 2],
    /// The back buffer's size, or one that fits inside it, shown in the middle pixel for pixel.
    pub(crate) picture: [u32; 2],
}

impl Stage {
    /// A back buffer of the picture's own size, which the window stretches to its own.
    pub(crate) fn all_of(size: [u32; 2]) -> Self {
        Self { back: size, picture: size }
    }

    /// The part of the back buffer the picture covers; `None`: all of it.
    fn part(self) -> Option<D3D12_VIEWPORT> {
        if self.back == self.picture {
            return aspect_viewport(self.back);
        }
        let beside = |n: usize| (self.back[n].saturating_sub(self.picture[n]) / 2) as f32;
        Some(D3D12_VIEWPORT {
            TopLeftX: beside(0),
            TopLeftY: beside(1),
            Width: self.picture[0] as f32,
            Height: self.picture[1] as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        })
    }
}

/// The size of the back buffer that shows a picture of `picture` in a window of `window`: the window's
/// where the picture fills it one way and leaves room the other (2560x1440 on a screen of 2560x1600), so
/// that every pixel of it is one of the screen's. A back buffer of the picture's size would hold it
/// squeezed, for the window to stretch it back. In every other case the picture's own.
pub(crate) fn back_for(picture: [u32; 2], window: Option<[u32; 2]>) -> [u32; 2] {
    let Some(window) = window else { return picture };
    let bars = |a: usize, b: usize| window[a] == picture[a] && window[b] > picture[b];
    if !stretched() && (bars(0, 1) || bars(1, 0)) { window } else { picture }
}

/// Whether the picture is to fill a window of another shape (`VCRR_STRETCH=1`).
fn stretched() -> bool {
    static STRETCH: OnceLock<bool> = OnceLock::new();
    *STRETCH.get_or_init(|| std::env::var("VCRR_STRETCH").is_ok_and(|v| v.trim() == "1"))
}

/// How a plane is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    /// In place of what the target holds.
    Alone,
    /// Blended over what the target holds.
    Over,
    /// With the picture below it, in place of what the target holds.
    Both,
}

/// What the planes are drawn with: the heap of their views, the root
/// signature, and a pipeline for each back buffer format and way of drawing
/// (`None`: the host refused).
struct Pass {
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
    root: ID3D12RootSignature,
    made: Mutex<Vec<(i32, Way, Option<ID3D12PipelineState>)>>,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

fn pass(device: &ID3D12Device) -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| match Pass::new(device) {
        Ok(pass) => Some(pass),
        Err(e) => {
            tracing::warn!(error = %e, "present planes: nothing to draw them with, only the first is shown, if it has the window's size");
            None
        }
    })
    .as_ref()
}

impl Pass {
    fn new(device: &ID3D12Device) -> windows::core::Result<Pass> {
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        let range = D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: PER_DRAW,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND,
        };
        let params = [
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 1, pDescriptorRanges: &range },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    Constants: D3D12_ROOT_CONSTANTS {
                        ShaderRegister: 0,
                        RegisterSpace: 0,
                        Num32BitValues: 4,
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
        ];
        let sampler = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
            MaxLOD: f32::MAX,
            ShaderRegister: 0,
            RegisterSpace: 0,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            ..Default::default()
        };
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            NumStaticSamplers: 1,
            pStaticSamplers: &sampler,
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        // SAFETY: the description points at the live parameter, range and
        // sampler; the blob's bytes are used before it is dropped; plain
        // heap creation and queries.
        unsafe {
            let mut blob: Option<windows::Win32::Graphics::Direct3D::ID3DBlob> = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
            let blob = blob.ok_or_else(windows::core::Error::empty)?;
            let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
            let root: ID3D12RootSignature = device.CreateRootSignature(0, bytes)?;
            let views: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: kind,
                NumDescriptors: VIEWS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })?;
            Ok(Pass {
                cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                step: device.GetDescriptorHandleIncrementSize(kind),
                views,
                next: AtomicU32::new(0),
                root,
                made: Mutex::default(),
            })
        }
    }

    /// The pipeline that draws into a target of `format` in `way`.
    fn pipeline(&self, device: &ID3D12Device, format: DXGI_FORMAT, way: Way) -> Option<ID3D12PipelineState> {
        let mut made = self.made.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, _, pipeline)) = made.iter().find(|m| (m.0, m.1) == (format.0, way)) {
            return pipeline.clone();
        }
        let pipeline = match self.make(device, format, way) {
            Ok(pipeline) => Some(pipeline),
            Err(e) => {
                tracing::warn!(error = %e, format = format.0, ?way, "present planes: no pipeline to draw one, it is not shown");
                None
            }
        };
        made.push((format.0, way, pipeline.clone()));
        pipeline
    }

    fn make(&self, device: &ID3D12Device, format: DXGI_FORMAT, way: Way) -> windows::core::Result<ID3D12PipelineState> {
        use windows::core::s;
        let vs = crate::host::compile(SOURCE, s!("corner"), s!("vs_5_1"))?;
        let entry = if way == Way::Both { s!("both") } else { s!("texel") };
        let ps = crate::host::compile(SOURCE, entry, s!("ps_5_1"))?;
        let code = |bytes: &[u8]| D3D12_SHADER_BYTECODE { pShaderBytecode: bytes.as_ptr().cast(), BytecodeLength: bytes.len() };
        let mut blending = D3D12_BLEND_DESC::default();
        blending.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: (way == Way::Over).into(),
            SrcBlend: D3D12_BLEND_ONE,
            DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: D3D12_BLEND_ONE,
            DestBlendAlpha: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            LogicOp: D3D12_LOGIC_OP_NOOP,
            RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
            ..Default::default()
        };
        let mut targets = [DXGI_FORMAT_UNKNOWN; 8];
        targets[0] = format;
        // SAFETY: the description points at live data through the call.
        unsafe {
            let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&self.root),
                VS: code(&vs[..]),
                PS: code(&ps[..]),
                BlendState: blending,
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC {
                    FillMode: D3D12_FILL_MODE_SOLID,
                    CullMode: D3D12_CULL_MODE_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                NumRenderTargets: 1,
                RTVFormats: targets,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                ..Default::default()
            };
            device.CreateGraphicsPipelineState(&desc)
        }
    }
}

/// Records into `list`, a list of the layer's own, the draw of `plane`
/// over all of `back`: `back` a render target of `size` and `format`,
/// `plane` readable by pixel shaders and viewed as `viewed`; blended over
/// what `back` holds (`blend`) or in place of it. The draw sets the list's
/// descriptor heap, root signature, pipeline, target, viewport, scissor
/// and topology and puts none of them back. False if nothing was drawn.
/// Computes an aspect-preserving viewport inside `buf` (`[buf_w, buf_h]`) for a window
/// client size `win` (`[win_w, win_h]`) so DWM's stretch onto 16:10 (`1920x1200`),
/// 21:9 (`3440x1440`), or 32:9 (`5120x1440`) monitors produces unstretched square pixels
/// with black letterbox/pillarbox bars (Issue #22). Returns `None` when the aspect ratio
/// already matches within 1% (all 16:9 monitors) or when `VCRR_STRETCH=1` is set.
pub(crate) fn aspect_viewport_for(buf: [u32; 2], win: [u32; 2]) -> Option<D3D12_VIEWPORT> {
    if buf[0] == 0 || buf[1] == 0 || win[0] == 0 || win[1] == 0 {
        return None;
    }
    let buf_ar = buf[0] as f32 / buf[1] as f32;
    let win_ar = win[0] as f32 / win[1] as f32;
    if (win_ar - buf_ar).abs() / buf_ar < 0.01 {
        return None;
    }
    let (bw, bh) = (buf[0] as f32, buf[1] as f32);
    let (x, y, w, h) = if win_ar < buf_ar {
        // Taller monitor (e.g. 1920x1200 16:10): letterbox top & bottom.
        let h = bh * (win_ar / buf_ar);
        (0.0, (bh - h) * 0.5, bw, h)
    } else {
        // Wider monitor (e.g. 3440x1440 21:9, 5120x1440 32:9): pillarbox left & right.
        let w = bw * (buf_ar / win_ar);
        ((bw - w) * 0.5, 0.0, w, bh)
    };
    Some(D3D12_VIEWPORT {
        TopLeftX: x,
        TopLeftY: y,
        Width: w,
        Height: h,
        MinDepth: 0.0,
        MaxDepth: 1.0,
    })
}

pub(crate) fn aspect_viewport(buf: [u32; 2]) -> Option<D3D12_VIEWPORT> {
    if stretched() {
        return None;
    }
    let win = crate::host::shown_client_size()?;
    aspect_viewport_for(buf, win)
}

/// The part of the output's width that an interface plane covers: a 16:9 one keeps its shape on a wider output.
fn interface_part(size: [u32; 2], plane: &D3D12_RESOURCE_DESC) -> f32 {
    let native = vcrr_core::NATIVE_OUTPUT.get() == Some(&(size[0], size[1]));
    if native && plane.Height > 0 && plane.Width * 9 == u64::from(plane.Height) * 16 {
        crate::hud_layout::stage_part(size[0] as f32, size[1] as f32)
    } else {
        1.0
    }
}

#[inline(never)]
pub(crate) fn record(
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    size: [u32; 2],
    format: DXGI_FORMAT,
    plane: &ID3D12Resource,
    viewed: DXGI_FORMAT,
    blend: bool,
) -> bool {
    record_in(host, list, back, Stage::all_of(size), format, plane, viewed, blend)
}

/// [`record`] into the part of `back` that `stage` gives the picture.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn record_in(
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    stage: Stage,
    format: DXGI_FORMAT,
    plane: &ID3D12Resource,
    viewed: DXGI_FORMAT,
    blend: bool,
) -> bool {
    draw(host, list, back, stage, format, (plane, viewed), if blend { Way::Over } else { Way::Alone }, None)
}

/// Records into `list` the draw of `plane` (the resource and the format it
/// is viewed as) over the picture `under`, both readable by pixel shaders,
/// into the part of `back` that `stage` gives the picture: what a copy of
/// `under` and [`record`] of `plane` blended over it come to. `under` has
/// the picture's size and the format of `back`, which is written once and
/// not read. As for [`record`] else.
#[inline(never)]
pub(crate) fn record_both(
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    stage: Stage,
    format: DXGI_FORMAT,
    under: &ID3D12Resource,
    plane: (&ID3D12Resource, DXGI_FORMAT),
) -> bool {
    draw(host, list, back, stage, format, plane, Way::Both, Some(under))
}

#[allow(clippy::too_many_arguments)]
fn draw(
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    placed: Stage,
    format: DXGI_FORMAT,
    (plane, viewed): (&ID3D12Resource, DXGI_FORMAT),
    way: Way,
    under: Option<&ID3D12Resource>,
) -> bool {
    let Some(pass) = pass(&host.device) else { return false };
    let Some(pipeline) = pass.pipeline(&host.device, format, way) else { return false };
    let blend = way != Way::Alone;
    let slot = pass.next.fetch_add(1, Ordering::Relaxed) % (VIEWS / PER_DRAW) * PER_DRAW;
    let view = |format| D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: format,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() },
        },
    };
    let place = |n: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: pass.cpu + ((slot + n) * pass.step) as usize };
    let gpu = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: pass.gpu + u64::from(slot * pass.step) };
    let target = host.rtv(0, Some(back), None);
    // SAFETY: an open list; a slot of our heap; live resources and objects
    // (the pass's own live as long as the process).
    unsafe {
        for (n, shown, format) in [Some((0, plane, viewed)), under.map(|u| (1, u, format))].into_iter().flatten() {
            host.device.CreateShaderResourceView(shown, Some(&view(format)), place(n));
            crate::shows::wrote(place(n), Some(shown), "as a pass's view of a plane");
        }
        list.SetDescriptorHeaps(&[Some(pass.views.clone())]);
        list.SetGraphicsRootSignature(&pass.root);
        list.SetPipelineState(&pipeline);
        list.SetGraphicsRootDescriptorTable(0, gpu);
        let hdr = crate::hdr::hdr_active();
        let exposure_mul = if blend { 1.0f32 } else { exposure_ev().exp2() };
        let paper_white = crate::hdr::paper_white();
        let flags: u32 = if hdr && blend {
            2
        } else if hdr {
            1
        } else {
            0
        } | if blend && crate::hud_layout::selected_edges() { EDGES } else { 0 }
            | if way == Way::Over { OVER } else { 0 };
        let stage = if blend { interface_part(placed.picture, &plane.GetDesc()) } else { 1.0 };
        let constants = [exposure_mul.to_bits(), paper_white.to_bits(), flags, stage.to_bits()];
        list.SetGraphicsRoot32BitConstants(1, constants.len() as u32, constants.as_ptr().cast(), 0);
        let size = placed.back;
        let window_viewport = placed.part();
        let vp = window_viewport.unwrap_or(D3D12_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: size[0] as f32,
            Height: size[1] as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        });
        if way != Way::Over && window_viewport.is_some() {
            list.ClearRenderTargetView(target, &[0.0, 0.0, 0.0, 1.0], None);
        }
        list.OMSetRenderTargets(1, Some(&target), false, None);
        list.RSSetViewports(&[vp]);
        list.RSSetScissorRects(&[RECT { left: 0, top: 0, right: size[0] as i32, bottom: size[1] as i32 }]);
        list.IASetPrimitiveTopology(windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY(4));
        list.DrawInstanced(3, 1, 0, 0);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plane_shaders_compile() {
        use windows::core::s;
        crate::host::compile(SOURCE, s!("corner"), s!("vs_5_1")).expect("corner");
        crate::host::compile(SOURCE, s!("texel"), s!("ps_5_1")).expect("texel");
        crate::host::compile(SOURCE, s!("both"), s!("ps_5_1")).expect("both");
    }

    const OUT: [usize; 2] = [344, 144];

    /// One row of a 344x144 output after a 640x360 interface of `texel`s (premultiplied) is laid over a white picture.
    fn laid(row: usize, flags: u32, texel: impl Fn(f32, f32) -> [u8; 4]) -> Vec<[u8; 4]> {
        drawn(Way::Over, row, flags, texel)
    }

    /// [`laid`], drawn in `way`.
    fn drawn(way: Way, row: usize, flags: u32, texel: impl Fn(f32, f32) -> [u8; 4]) -> Vec<[u8; 4]> {
        use windows::core::Interface;
        const PLANE: [usize; 2] = [640, 360];
        const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
        let whole = |r: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: a borrowed pointer, used while `r` lives.
            pResource: unsafe { std::mem::transmute_copy(r) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        let rows = |r: &ID3D12Resource, size: [usize; 2]| D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: as above.
            pResource: unsafe { std::mem::transmute_copy(r) },
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: FORMAT, Width: size[0] as u32, Height: size[1] as u32, Depth: 1, RowPitch: 4096 },
                },
            },
        };
        let turn = |r: &ID3D12Resource, before, after| D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    // SAFETY: as above.
                    pResource: unsafe { std::mem::transmute_copy(r) },
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: before,
                    StateAfter: after,
                }),
            },
            ..Default::default()
        };
        // SAFETY: plain use of a device of the test's own; everything lives until the fence has passed.
        unsafe {
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(None, windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0, &mut device).unwrap();
            let device = device.unwrap();
            let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC::default()).unwrap();
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
            let made = |kind, size: [usize; 2], buffer: bool, flags, state| {
                let mut made: Option<ID3D12Resource> = None;
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: if buffer { D3D12_RESOURCE_DIMENSION_BUFFER } else { D3D12_RESOURCE_DIMENSION_TEXTURE2D },
                    Width: size[0] as u64,
                    Height: size[1] as u32,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    Format: if buffer { DXGI_FORMAT_UNKNOWN } else { FORMAT },
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Layout: if buffer { D3D12_TEXTURE_LAYOUT_ROW_MAJOR } else { D3D12_TEXTURE_LAYOUT_UNKNOWN },
                    Flags: flags,
                    ..Default::default()
                };
                let heap = D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() };
                device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made).unwrap();
                made.unwrap()
            };
            let none = D3D12_RESOURCE_FLAG_NONE;
            let up = made(D3D12_HEAP_TYPE_UPLOAD, [4096 * PLANE[1], 1], true, none, D3D12_RESOURCE_STATE_GENERIC_READ);
            let mut at = std::ptr::null_mut();
            up.Map(0, None, Some(&mut at)).unwrap();
            for y in 0..PLANE[1] {
                for x in 0..PLANE[0] {
                    let t = texel((x as f32 + 0.5) / PLANE[0] as f32, (y as f32 + 0.5) / PLANE[1] as f32);
                    at.cast::<u8>().add(y * 4096 + x * 4).cast::<[u8; 4]>().write(t);
                }
            }
            up.Unmap(0, None);
            let plane = made(D3D12_HEAP_TYPE_DEFAULT, PLANE, false, none, D3D12_RESOURCE_STATE_COPY_DEST);
            list.CopyTextureRegion(&whole(&plane), 0, 0, 0, &rows(&up, PLANE), None);
            list.ResourceBarrier(&[turn(&plane, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_ALL_SHADER_RESOURCE)]);
            let out = made(D3D12_HEAP_TYPE_DEFAULT, OUT, false, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET, D3D12_RESOURCE_STATE_RENDER_TARGET);
            let targets: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: 1, ..Default::default() })
                .unwrap();
            let target = targets.GetCPUDescriptorHandleForHeapStart();
            device.CreateRenderTargetView(&out, None, target);
            let pass = Pass::new(&device).unwrap();
            let pipeline = pass.pipeline(&device, FORMAT, way).unwrap();
            // The picture: white in the target, or in a texture read with the interface.
            let under = made(D3D12_HEAP_TYPE_DEFAULT, OUT, false, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET, D3D12_RESOURCE_STATE_RENDER_TARGET);
            for (n, shown) in [&plane, &under].into_iter().enumerate() {
                let at = pass.cpu + n * pass.step as usize;
                device.CreateShaderResourceView(shown, None, D3D12_CPU_DESCRIPTOR_HANDLE { ptr: at });
            }
            if way == Way::Both {
                device.CreateRenderTargetView(&under, None, target);
            }
            list.ClearRenderTargetView(target, &[1.0; 4], None);
            list.ResourceBarrier(&[turn(&under, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_ALL_SHADER_RESOURCE)]);
            device.CreateRenderTargetView(&out, None, target);
            list.SetDescriptorHeaps(&[Some(pass.views.clone())]);
            list.SetGraphicsRootSignature(&pass.root);
            list.SetPipelineState(&pipeline);
            list.SetGraphicsRootDescriptorTable(0, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: pass.gpu });
            let stage = crate::hud_layout::stage_part(OUT[0] as f32, OUT[1] as f32);
            let constants = [1f32.to_bits(), 0, flags, stage.to_bits()];
            list.SetGraphicsRoot32BitConstants(1, 4, constants.as_ptr().cast(), 0);
            list.OMSetRenderTargets(1, Some(&target), false, None);
            list.RSSetViewports(&[D3D12_VIEWPORT { Width: OUT[0] as f32, Height: OUT[1] as f32, MaxDepth: 1.0, ..Default::default() }]);
            list.RSSetScissorRects(&[RECT { left: 0, top: 0, right: OUT[0] as i32, bottom: OUT[1] as i32 }]);
            list.IASetPrimitiveTopology(windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY(4));
            list.DrawInstanced(3, 1, 0, 0);
            list.ResourceBarrier(&[turn(&out, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            let back = made(D3D12_HEAP_TYPE_READBACK, [4096 * OUT[1], 1], true, none, D3D12_RESOURCE_STATE_COPY_DEST);
            list.CopyTextureRegion(&rows(&back, OUT), 0, 0, 0, &whole(&out), None);
            list.Close().unwrap();
            queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            queue.Signal(&fence, 1).unwrap();
            // No event: returns once the fence is there.
            fence.SetEventOnCompletion(1, windows::Win32::Foundation::HANDLE::default()).unwrap();
            let mut at = std::ptr::null_mut();
            back.Map(0, None, Some(&mut at)).unwrap();
            let line = std::slice::from_raw_parts(at.cast::<u8>().add(row * 4096).cast::<[u8; 4]>(), OUT[0]).to_vec();
            back.Unmap(0, None);
            line
        }
    }

    /// Where the pixels of one colour begin and end in a row.
    fn span(line: &[[u8; 4]], colour: [u8; 4]) -> Option<(usize, usize)> {
        let near = |t: &[u8; 4]| t.iter().zip(colour).all(|(a, b)| a.abs_diff(b) < 40);
        Some((line.iter().position(near)?, line.iter().rposition(near)? + 1))
    }

    const MAP: [u8; 4] = [255, 0, 0, 255];
    const MONEY: [u8; 4] = [0, 255, 0, 255];
    const WORDS: [u8; 4] = [0, 0, 255, 255];

    /// A map at the left, words in the middle, money at the right; `shade` over the rest, as a fade is.
    fn hud(shade: u8) -> impl Fn(f32, f32) -> [u8; 4] {
        move |x, y| match x {
            _ if y < 0.3 => [0, 0, 0, shade],
            0.02..0.18 => MAP,
            0.30..0.70 => WORDS,
            0.92..0.99 => MONEY,
            _ => [0, 0, 0, shade],
        }
    }

    #[test]
    fn on_a_wider_screen_the_huds_sides_go_to_its_edges_and_the_words_stay_in_the_middle() {
        let line = laid(100, EDGES, hud(0));
        // 256 of the 344 columns are the 16:9 interface, 44 on each side of it.
        let near = |found: Option<(usize, usize)>, from: usize, to: usize| {
            let (a, b) = found.unwrap();
            assert!(a.abs_diff(from) <= 1 && b.abs_diff(to) <= 1, "{a}..{b}, not {from}..{to}");
        };
        near(span(&line, MAP), 5, 46);
        near(span(&line, WORDS), 44 + 77, 44 + 179);
        near(span(&line, MONEY), 88 + 236, 88 + 253);
        assert_eq!(line[70], [255; 4], "the world shows between them");
        // In a fade they stay where they are, and the fade has no seam.
        let line = laid(100, EDGES, hud(128));
        near(span(&line, MAP), 5, 46);
        for x in [1, 60, 100, 240, 300, 342] {
            assert!(line[x][0].abs_diff(127) <= 1, "{x}: {:?}", line[x]);
        }
    }

    #[test]
    fn leaving_out_empty_texels_changes_no_pixel() {
        for (row, shade) in [(100, 0), (20, 0), (100, 128), (100, 1)] {
            assert_eq!(laid(row, OVER, hud(shade)), laid(row, 0, hud(shade)), "row {row}, shade {shade}");
            assert_eq!(laid(row, EDGES | OVER, hud(shade)), laid(row, EDGES, hud(shade)), "row {row}, shade {shade}, at the edges");
        }
    }

    #[test]
    fn drawing_the_picture_with_the_interface_changes_no_pixel() {
        for (row, shade) in [(100, 0), (20, 0), (100, 128), (100, 1)] {
            for flags in [0, EDGES] {
                let at_once = drawn(Way::Both, row, flags, hud(shade));
                assert_eq!(at_once, laid(row, flags, hud(shade)), "row {row}, shade {shade}, flags {flags}");
            }
        }
    }

    #[test]
    fn a_menu_and_the_centred_choice_keep_the_interface_whole() {
        let line = laid(100, 0, hud(0));
        assert!(span(&line, MAP).unwrap().0.abs_diff(44 + 5) <= 1);
        // A menu: something in every column.
        let menu = |x: f32, y: f32| if y < 0.1 { [90, 90, 90, 255] } else { hud(200)(x, y) };
        let line = laid(100, EDGES, menu);
        assert!(span(&line, MAP).unwrap().0.abs_diff(44 + 5) <= 1);
        assert!(line[1][0].abs_diff(55) <= 1, "{:?}", line[1]);
    }

    #[test]
    fn a_picture_that_fits_the_window_is_shown_pixel_for_pixel() {
        assert_eq!(back_for([2560, 1440], Some([2560, 1600])), [2560, 1600]);
        assert_eq!(back_for([2560, 1440], Some([3440, 1440])), [3440, 1440]);
        // The window's own shape, one it has to stretch to, one too small, none yet: a buffer of the picture's size.
        for window in [Some([2560, 1440]), Some([3840, 2400]), Some([1920, 1200]), Some([2560, 1400]), None] {
            assert_eq!(back_for([2560, 1440], window), [2560, 1440], "{window:?}");
        }
        let part = Stage { back: [2560, 1600], picture: [2560, 1440] }.part().unwrap();
        assert_eq!([part.TopLeftX, part.TopLeftY, part.Width, part.Height], [0.0, 80.0, 2560.0, 1440.0]);
    }

    #[test]
    fn aspect_viewport_matches_16_9_and_letterboxes_16_10_and_21_9() {
        assert!(aspect_viewport_for([3840, 2160], [1920, 1080]).is_none());
        assert!(aspect_viewport_for([3840, 2160], [2560, 1440]).is_none());
        // 1920x1200 (16:10): letterboxed vertically so displayed image is 1920x1080
        let vp = aspect_viewport_for([3840, 2160], [1920, 1200]).unwrap();
        assert_eq!(vp.TopLeftX, 0.0);
        assert!((vp.Height - 1944.0).abs() < 0.5);
        assert!((vp.TopLeftY - 108.0).abs() < 0.5);
        // 3440x1440 (21:9): pillarboxed horizontally so displayed image is 2560x1440
        let uw = aspect_viewport_for([3840, 2160], [3440, 1440]).unwrap();
        assert_eq!(uw.TopLeftY, 0.0);
        assert!((uw.Width - 2857.67).abs() < 1.0);
    }
}
