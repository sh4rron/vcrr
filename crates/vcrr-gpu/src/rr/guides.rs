//! More guides for Ray Reconstruction, made of the reflections' raw rays (the `rr_guides` option
//! on, with the reflection filter off: `crate::rr::raw`). Off, nothing here runs.
//!
//! - the hit distance of each pixel's own reflection ray ([`hit`], [`distance`]): the reflection
//!   trace's distances and ray words, taken where the trace runs and checked on the card to be of
//!   the frame and camera of the upscaling, in place of the title's half-grid distance;
//! - the motion of what the reflections show ([`specular_motion`]): where the reflected point
//!   was at the upscaling before, its object's own motion included ([`object_motion`]); given,
//!   Ray Reconstruction takes it in place of the hit distance;
//! - the water surface in place of the bed under it ([`water`]): its normal, roughness and
//!   reflectivity and the water ray's distance;
//! - glass in place of the room behind it ([`glass`]): the pane's normal, roughness and
//!   reflectivity, the glass ray's distance, and the pane's depth for the reflections' motion;
//! - the G-buffer's normals read as the title packs them (x in the upper 12 bits);
//! - where the title's skin lighting changed the picture ([`skin`]): the one guide here that is
//!   not made of the reflections' rays, taken in the title's lists around its skin light's draws.
//!
//! Each part has a switch for comparisons: `VCRR_RR_GUIDE_HIT`, `VCRR_RR_GUIDE_MOTION`,
//! `VCRR_RR_OBJECT_MOTION`, `VCRR_RR_GUIDE_WATER`, `VCRR_RR_GUIDE_GLASS`, `VCRR_RR_GUIDE_NORMALS`
//! and `VCRR_RR_GUIDE_SKIN` (`0` turns it off).

pub(crate) mod distance;
pub(crate) mod glass;
pub(crate) mod hit;
pub(crate) mod object_motion;
pub(crate) mod respond;
pub(crate) mod skin;
pub(crate) mod smudge;
pub(crate) mod specular_motion;
pub(crate) mod water;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::host::HostList;

/// Logs a tracing event at most once per call site.
macro_rules! said_once {
    ($level:ident, $($arg:tt)+) => {{
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| tracing::$level!($($arg)+));
    }};
}
pub(crate) use said_once;

/// Asked at the start (`apps/beer` `run.rs`): the option on and the raw reflections running.
static ON: AtomicBool = AtomicBool::new(false);
static FIDELITY: AtomicBool = AtomicBool::new(true);

pub fn set_fidelity(full: bool) {
    FIDELITY.store(full, Relaxed);
}

pub fn fidelity() -> bool {
    FIDELITY.load(Relaxed)
}

pub fn set_responsivity(on: Option<bool>) {
    respond::set_override(on);
}

/// The guides for this run: set once, before the title runs.
pub fn ask(on: bool) {
    ON.store(on, Relaxed);
}

/// Whether the guides are made this run.
pub fn on() -> bool {
    ON.load(Relaxed) && super::raw::on()
}

/// Whether `VCRR_RR_<name>=0` turns a part off: read once, as the environment is the launch's.
fn part_on(cell: &OnceLock<bool>, name: &str) -> bool {
    *cell.get_or_init(|| !matches!(std::env::var(name).as_deref().map(str::trim), Ok("0" | "off" | "false")))
}

/// The reflection rays' own hit distance (`VCRR_RR_GUIDE_HIT`).
pub(crate) fn hit_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    on() && part_on(&ON, "VCRR_RR_GUIDE_HIT")
}

/// The reflections' motion (`VCRR_RR_GUIDE_MOTION`); made of the hit distance.
pub(crate) fn motion_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    hit_on() && part_on(&ON, "VCRR_RR_GUIDE_MOTION")
}

/// The reflected objects' own motion in it (`VCRR_RR_OBJECT_MOTION`).
pub(crate) fn object_motion_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    motion_on() && part_on(&ON, "VCRR_RR_OBJECT_MOTION")
}

/// The water surface's guides (`VCRR_RR_GUIDE_WATER`); with the hit distance.
pub(crate) fn water_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    hit_on() && part_on(&ON, "VCRR_RR_GUIDE_WATER")
}

/// The guides of glass (`VCRR_RR_GUIDE_GLASS`); with the hit distance.
pub(crate) fn glass_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    hit_on() && part_on(&ON, "VCRR_RR_GUIDE_GLASS")
}

/// The G-buffer's normals read with x in the upper 12 bits (`VCRR_RR_GUIDE_NORMALS`), unless
/// [`normals_low`].
pub(crate) fn normals_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    on() && part_on(&ON, "VCRR_RR_GUIDE_NORMALS") && !normals_low()
}

/// `VCRR_RR_NORMALS_LOW=1` (off by default): the octahedral normals of the G-buffer and of the
/// water read with x in the lower 12 bits, as the title's own indirect light resolve
/// (`34fb51b8a0312e82`) and the glass guide read them, in place of the upper 12 bits the guides
/// read them with by default. Which is right is to be seen in a run: with the wrong one each
/// normal is mirrored across the diagonal, and Ray Reconstruction is given normals that turn
/// with x and y swapped.
pub(crate) fn normals_low() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("VCRR_RR_NORMALS_LOW").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
    })
}

/// Where the title's skin lighting changed the picture (`VCRR_RR_GUIDE_SKIN`).
pub(crate) fn skin_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    on() && part_on(&ON, "VCRR_RR_GUIDE_SKIN")
}

/// The pane's own dirt and dust as a layer of its own (`VCRR_RR_GUIDE_SMUDGE`): with the glass
/// programs the translator changed for it (`vcrr_shader::emit::rr_smudge`).
pub(crate) fn smudge_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    on() && vcrr_shader::emit::rr_smudge() && part_on(&ON, "VCRR_RR_GUIDE_SMUDGE")
}

/// A diagnostic for comparing pictures at one spot (`VCRR_RR_GUIDES_BLINK=<seconds>`): the
/// glass guide, the skin guide and the glass smudge layer go off and on again every so many
/// seconds, and the smudge pass draws a green square in the top left corner while they are
/// on (which also shows that Ray Reconstruction lays the transparency layer over its
/// picture). None without the switch; else whether they are on now.
pub(crate) fn blink() -> Option<bool> {
    static EVERY: OnceLock<Option<(u64, std::time::Instant)>> = OnceLock::new();
    let (every, start) = (*EVERY.get_or_init(|| {
        let seconds = std::env::var("VCRR_RR_GUIDES_BLINK").ok()?.trim().parse::<u64>().ok().filter(|s| *s > 0)?;
        tracing::info!(seconds, "Ray Reconstruction guides: glass, skin and smudges go off and on (VCRR_RR_GUIDES_BLINK)");
        Some((seconds, std::time::Instant::now()))
    }))?;
    Some((start.elapsed().as_secs() / every).is_multiple_of(2))
}

/// Whether [`blink`] has its parts off now.
pub(crate) fn blink_off() -> bool {
    blink() == Some(false)
}

/// The frames a capture stays good for.
pub(crate) const FRESH_FRAMES: u64 = 4;

/// The title's camera-relative view and right-handed projection, as its 480-byte view constants
/// hold them: rotation (words 0..16), projection with the jitter in its third row (16..32),
/// the rotation's inverse (32..48) and the title's origin offset (48..51).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Camera {
    pub world_to_view: [[f32; 4]; 4],
    pub view_to_world: [[f32; 4]; 4],
    /// The title's origin offset in world axes.
    pub position: [f32; 3],
    pub scale: [f32; 2],
    pub jitter: [f32; 2],
    pub projection: [[f32; 4]; 4],
    pub inverse_projection: [[f32; 4]; 4],
}

/// The identity matrix: the tests' cameras, and the reflections' motion when the frame's
/// matrix cannot be inverted.
pub(crate) const IDENTITY: [[f32; 4]; 4] = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

impl Camera {
    /// The camera of 120 words of view constants, if they are one.
    pub(crate) fn of_words(words: &[u32]) -> Option<Camera> {
        if words.len() < 51 {
            return None;
        }
        let word = |i: usize| f32::from_bits(words[i]);
        let block = |at: usize| -> [[f32; 4]; 4] { std::array::from_fn(|r| std::array::from_fn(|c| word(at + r * 4 + c))) };
        let (rotation, inverse) = (block(0), block(32));
        let rotation_rows = (0..3).all(|i| {
            let len2: f32 = (0..3).map(|k| rotation[i][k] * rotation[i][k]).sum();
            let orth = (0..3).all(|j| i == j || (0..3).map(|k| rotation[i][k] * rotation[j][k]).sum::<f32>().abs() < 1e-3);
            (len2 - 1.0).abs() < 1e-3 && rotation[i][3] == 0.0 && inverse[i][3] == 0.0 && orth
        });
        let no_translation = rotation[3] == [0.0, 0.0, 0.0, 1.0] && inverse[3] == [0.0, 0.0, 0.0, 1.0];
        let transposed = (0..3).all(|i| (0..3).all(|j| (rotation[i][j] - inverse[j][i]).abs() < 1e-4));
        let position = [word(48), word(49), word(50)];
        let mut projection = block(16);
        let scale = [word(16), word(21)];
        if !(rotation_rows
            && no_translation
            && transposed
            && position.iter().all(|v| v.is_finite())
            && projection.iter().flatten().all(|v| v.is_finite())
            && scale.iter().all(|&v| v > 0.0)
            && projection[2][3] == -1.0
            && projection[3][3] == 0.0)
        {
            return None;
        }
        let jitter = [projection[2][0], projection[2][1]];
        projection[2][0] = 0.0;
        projection[2][1] = 0.0;
        let inverse_projection = invert(&projection)?;
        Some(Camera { world_to_view: rotation, view_to_world: inverse, position, scale, jitter, projection, inverse_projection })
    }

    /// The camera of 480 bytes of view constants.
    pub(crate) fn of_bytes(bytes: &[u8; 480]) -> Option<Camera> {
        let words: Vec<u32> = bytes.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        Camera::of_words(&words)
    }

    fn eye_position(&self) -> [f32; 3] {
        self.position.map(|offset| -offset)
    }

    /// This frame's clip space to the camera's clip space of `previous` (row vectors).
    pub(crate) fn clip_to_previous(&self, previous: &Camera) -> [[f32; 4]; 4] {
        let multiply = |left: &[[f32; 4]; 4], right: &[[f32; 4]; 4]| -> [[f32; 4]; 4] {
            std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|k| left[r][k] * right[k][c]).sum()))
        };
        let mut relative = multiply(&self.view_to_world, &previous.world_to_view);
        let current_eye = self.eye_position();
        let previous_eye = previous.eye_position();
        for (axis, out) in relative[3][..3].iter_mut().enumerate() {
            *out = (0..3).map(|i| (current_eye[i] - previous_eye[i]) * previous.world_to_view[i][axis]).sum();
        }
        multiply(&multiply(&self.inverse_projection, &relative), &previous.projection)
    }

    /// The jitter in pixels of a `render`-sized upscaling, as the upscaler is given it.
    pub(crate) fn jitter_pixels(&self, render: [u32; 2]) -> [f32; 2] {
        [0, 1].map(|axis| self.jitter[axis] * render[axis] as f32 * [-0.5, 0.5][axis])
    }
}

/// The inverse of `m`, if it has one.
pub(crate) fn invert(m: &[[f32; 4]; 4]) -> Option<[[f32; 4]; 4]> {
    let mut a = [[0f64; 8]; 4];
    for r in 0..4 {
        for c in 0..4 {
            a[r][c] = f64::from(m[r][c]);
        }
        a[r][4 + r] = 1.0;
    }
    for col in 0..4 {
        let pivot = (col..4).max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()))?;
        if a[pivot][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, pivot);
        let p = a[col][col];
        for v in &mut a[col] {
            *v /= p;
        }
        for r in 0..4 {
            if r != col {
                let f = a[r][col];
                if f != 0.0 {
                    let row = a[col];
                    for (v, w) in a[r].iter_mut().zip(row) {
                        *v -= f * w;
                    }
                }
            }
        }
    }
    let out: [[f32; 4]; 4] = std::array::from_fn(|r| std::array::from_fn(|c| a[r][4 + c] as f32));
    out.iter().flatten().all(|v| v.is_finite()).then_some(out)
}

/// The upscaling's own inputs the guides read.
pub(crate) struct Frame<'a> {
    /// The title's depth texture (its object) and its host copy.
    pub depth_title: usize,
    pub depth: &'a ID3D12Resource,
    pub motion: &'a ID3D12Resource,
    /// The jitter in pixels, as the upscaler is given it.
    pub jitter: [f32; 2],
    /// The motion vectors' scale, as the upscaler is given it (0: 1).
    pub motion_scale: [f32; 2],
    pub reset: bool,
}

/// What the guides add to an upscaling.
#[derive(Default)]
pub(crate) struct Made {
    pub hit: Option<ID3D12Resource>,
    pub motion: Option<ID3D12Resource>,
    /// The responsivity mask ([`respond`]), with its switch on.
    pub responsivity: Option<ID3D12Resource>,
}

/// This upscaling's reflection tile, if one of its frame and camera is found: taken before the
/// G-buffer conversion, which then leaves the hit distance to [`record`].
pub(crate) fn take(list: &HostList, render: [u32; 2], frame: &Frame<'_>) -> Option<hit::Matched> {
    if !hit_on() {
        return None;
    }
    let now = crate::queue::presented() + 1;
    // (A trace without a camera of this jitter is another view's.)
    let matched = hit::take(list, now, frame.depth_title, frame.jitter, render).filter(|m| m.view.is_some());
    if matched.is_none() {
        said_once!(info, "Ray Reconstruction guides: an upscaling without a reflection tile of its frame (the half-grid hit distance stands in)");
    }
    matched
}

/// The camera of the upscaling before, with the number of its upscaling.
static LAST_CAMERA: Mutex<Option<(u64, Camera)>> = Mutex::new(None);
static UPSCALINGS: AtomicU64 = AtomicU64::new(0);

/// Records the guides of `tile` for a `render`-sized upscaling after the G-buffer conversion
/// (`albedo`: its diffuse albedo, `specular`: its specular albedo, `normals`: its normals with
/// roughness, all in shader-resource state; the water and glass passes write over them where
/// water and glass are).
pub(crate) fn record(
    list: &HostList,
    render: [u32; 2],
    frame: &Frame<'_>,
    tile: hit::Matched,
    albedo: &ID3D12Resource,
    specular: &ID3D12Resource,
    normals: &ID3D12Resource,
) -> Made {
    let mut made = Made::default();
    let Some(camera) = tile.view else {
        return made;
    };
    let seq = UPSCALINGS.fetch_add(1, Relaxed) + 1;
    let previous = {
        let mut last = LAST_CAMERA.lock().unwrap_or_else(|e| e.into_inner());
        let previous = last.filter(|(at, _)| *at + 1 == seq).map(|(_, c)| c);
        *last = Some((seq, camera));
        previous
    };
    let prior = previous.filter(|_| !frame.reset && !super::switching(true));
    crate::cardzones::own(list, "layer: RR guides, hit distance");
    let hit = match distance::record(list, render, &tile, frame.depth, normals, &camera) {
        Ok(hit) => hit,
        Err(why) => {
            said_once!(warn, "Ray Reconstruction guides: no hit distance: {why}");
            return made;
        }
    };
    said_once!(info, "Ray Reconstruction guides: the reflection rays' own hit distance is given");
    if water_on() {
        crate::cardzones::own(list, "layer: RR guides, water");
        match water::record(list, render, frame.depth, &camera, specular, normals, &hit) {
            Ok(true) => said_once!(info, "Ray Reconstruction guides: the water surface is given"),
            Ok(false) => {}
            Err(why) => said_once!(warn, "Ray Reconstruction guides: no water guides: {why}"),
        }
    }
    // The depth the reflections' motion starts from: the pane's where glass is in front.
    let mut reflector = None;
    if glass_on() && !blink_off() {
        crate::cardzones::own(list, "layer: RR guides, glass");
        match glass::record(list, render, frame.depth, &camera, albedo, specular, normals, &hit) {
            Ok(Some(depth)) => {
                said_once!(info, "Ray Reconstruction guides: glass is given");
                reflector = Some(depth);
            }
            Ok(None) => {}
            Err(why) => said_once!(warn, "Ray Reconstruction guides: no glass guides: {why}"),
        }
    }
    if respond::on() {
        let motion_scale = [0, 1].map(|i| {
            let scale = if frame.motion_scale[i] == 0.0 { 1.0 } else { frame.motion_scale[i] };
            scale / render[i].max(1) as f32
        });
        crate::cardzones::own(list, "layer: RR guides, responsivity");
        match respond::record(list, render, seq, frame.depth, frame.motion, &hit, normals, specular, &camera, prior.as_ref(), motion_scale) {
            Ok(mask) => {
                said_once!(info, "Ray Reconstruction guides: the responsivity mask is given (VCRR_RR_RESPONSIVITY)");
                made.responsivity = Some(mask);
            }
            Err(why) => said_once!(warn, "Ray Reconstruction guides: no responsivity mask: {why}"),
        }
    }
    if motion_on() {
        let motion_scale = [0, 1].map(|i| {
            let scale = if frame.motion_scale[i] == 0.0 { 1.0 } else { frame.motion_scale[i] };
            scale / render[i].max(1) as f32
        });
        crate::cardzones::own(list, "layer: RR guides, reflection motion");
        let owners = object_motion_on().then(|| tile.resources[1].get() as usize);
        let object = object_motion::prepare(list, render, &camera, prior.as_ref(), owners);
        let recorded = object.ok_or_else(|| "no buffers for the reflected objects' transforms".to_owned()).and_then(|object| {
            specular_motion::record(
                list,
                render,
                frame.depth,
                reflector.as_ref(),
                frame.motion,
                &hit,
                normals,
                &camera,
                prior.as_ref().unwrap_or(&camera),
                motion_scale,
                &object,
                seq,
                prior.is_some(),
            )
        });
        match recorded {
            Ok(motion) => {
                said_once!(info, "Ray Reconstruction guides: the reflections' motion is given");
                made.motion = Some(motion);
                return made;
            }
            Err(why) => said_once!(warn, "Ray Reconstruction guides: no reflection motion, the hit distance is given: {why}"),
        }
    }
    made.hit = Some(hit);
    made
}

/// A texture of the guides: `format`, `size`, resting in shader-resource state.
pub(crate) fn texture(device: &ID3D12Device, size: [u32; 2], format: DXGI_FORMAT) -> windows::core::Result<ID3D12Resource> {
    const DEFAULT_HEAP: D3D12_HEAP_PROPERTIES = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_DEFAULT,
        CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_UNKNOWN,
        MemoryPoolPreference: D3D12_MEMORY_POOL_UNKNOWN,
        CreationNodeMask: 0,
        VisibleNodeMask: 0,
    };
    let mut texture: Option<ID3D12Resource> = None;
    // SAFETY: a plain creation of a texture of ours.
    unsafe {
        device.CreateCommittedResource(
            &DEFAULT_HEAP,
            D3D12_HEAP_FLAG_NONE,
            &D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: u64::from(size[0]),
                Height: size[1],
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: format,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                ..Default::default()
            },
            D3D12_RESOURCE_STATE_ALL_SHADER_RESOURCE,
            None,
            &mut texture,
        )?;
    }
    let texture = texture.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
    crate::hostmem::committed(crate::hostmem::Pool::RayReconstruction, &DEFAULT_HEAP, &texture);
    Ok(texture)
}

/// A texture of `format` at `size`, kept in `cell` and made again when the size changes.
pub(crate) fn kept_texture(
    cell: &Mutex<Option<KeptTexture>>,
    size: [u32; 2],
    format: DXGI_FORMAT,
    what: &str,
) -> Result<ID3D12Resource, String> {
    let mut kept = cell.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = kept.as_ref()
        && k.0 == size
    {
        return Ok(k.1.clone());
    }
    *kept = None;
    let device = &crate::host::host().ok_or("no host device")?.device;
    let made = texture(device, size, format).map_err(|e| format!("{what} texture {}x{}: {e}", size[0], size[1]))?;
    tracing::info!(?size, "Ray Reconstruction guides: {what} texture made");
    *kept = Some(KeptTexture(size, made.clone()));
    Ok(made)
}

/// A texture of ours and its size.
pub(crate) struct KeptTexture([u32; 2], ID3D12Resource);
// SAFETY: D3D12 resources are free-threaded; reached under their cell's lock.
unsafe impl Send for KeptTexture {}

/// The guides' textures go when Ray Reconstruction is turned off.
pub(crate) fn release() {
    distance::release();
    glass::release();
    skin::release();
    smudge::release();
    specular_motion::release();
    respond::release();
}

/// A buffer of ours of `bytes`, unordered access allowed, in common state.
pub(crate) fn uav_buffer(device: &ID3D12Device, bytes: u64) -> Option<ID3D12Resource> {
    let mut resource: Option<ID3D12Resource> = None;
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: bytes,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    // SAFETY: a plain default-heap buffer.
    unsafe {
        device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut resource).ok()?;
    }
    resource
}

/// A compute pass of ours: its root signature (from the source's `[RootSignature(RS)]`) and
/// pipeline, for entry point `entry`.
pub(crate) struct Pass {
    pub root: ID3D12RootSignature,
    pub pso: ID3D12PipelineState,
}

// SAFETY: immutable, free-threaded D3D12 objects once made.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

impl Pass {
    pub(crate) fn new(device: &ID3D12Device, source: &str, entry: &str, root: Option<&ID3D12RootSignature>) -> Result<Pass, String> {
        let code = super::raw::compile_cs(source, entry).map_err(|e| format!("{entry}: {e}"))?;
        // SAFETY: the compiled code lives through the calls.
        unsafe {
            let root: ID3D12RootSignature = match root {
                Some(root) => root.clone(),
                None => device.CreateRootSignature(0, &code).map_err(|e| format!("{entry}: root signature: {e}"))?,
            };
            let pso: ID3D12PipelineState = device
                .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                    ..Default::default()
                })
                .map_err(|e| format!("{entry}: pipeline: {e}"))?;
            Ok(Pass { root, pso })
        }
    }
}

/// The host copy of a title texture noted at an earlier draw (`title`: its address), for `list`
/// to read. `None` once the title has released it: a change of a quality level frees the
/// frame's textures between a note and its use, and the address alone is then no texture.
pub(crate) fn noted_texture(list: &HostList, title: usize) -> Option<ID3D12Resource> {
    let held = crate::resource::held_texture(title)?;
    crate::dlss::input_resource(list, held.get()).cloned()
}

/// A shader-visible heap of `views` views for one pass, held by `list` until it has run.
pub(crate) fn view_heap(list: &HostList, device: &ID3D12Device, views: u32) -> Result<ID3D12DescriptorHeap, String> {
    // SAFETY: a plain creation of a shader-visible heap.
    let heap: ID3D12DescriptorHeap = unsafe {
        device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
            NumDescriptors: views,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
            ..Default::default()
        })
    }
    .map_err(|e| format!("views: {e}"))?;
    list.keep(&heap);
    Ok(heap)
}

/// The view format of a depth texture's depth.
pub(crate) fn depth_view_format(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    match format {
        DXGI_FORMAT_R32G8X24_TYPELESS => Some(DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS),
        DXGI_FORMAT_R24G8_TYPELESS => Some(DXGI_FORMAT_R24_UNORM_X8_TYPELESS),
        DXGI_FORMAT_R32_TYPELESS => Some(DXGI_FORMAT_R32_FLOAT),
        DXGI_FORMAT_R32_FLOAT | DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS | DXGI_FORMAT_R24_UNORM_X8_TYPELESS => Some(format),
        _ => None,
    }
}

/// A shader resource view of a 2D texture's first mip.
pub(crate) fn texture_srv(format: DXGI_FORMAT) -> D3D12_SHADER_RESOURCE_VIEW_DESC {
    D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: format,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 120 words of view constants: a rotation, a right-handed projection with `jitter` in its
    /// third row, the rotation's inverse and the origin offset.
    fn words(jitter: [f32; 2], position: [f32; 3]) -> Vec<u32> {
        let r = [[0.0f32, -1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let p = [[1.2f32, 0.0, 0.0, 0.0], [0.0, 2.1, 0.0, 0.0], [jitter[0], jitter[1], 0.0, -1.0], [0.0, 0.0, 0.1, 0.0]];
        let mut w = vec![0u32; 120];
        for row in 0..4 {
            for col in 0..4 {
                w[row * 4 + col] = r[row][col].to_bits();
                w[16 + row * 4 + col] = p[row][col].to_bits();
                w[32 + row * 4 + col] = r[col][row].to_bits();
            }
        }
        for (i, v) in position.iter().enumerate() {
            w[48 + i] = v.to_bits();
        }
        w
    }

    #[test]
    fn the_camera_takes_its_jitter_out_of_the_projection() {
        let camera = Camera::of_words(&words([0.002, -0.004], [1.0, 2.0, 3.0])).unwrap();
        assert_eq!(camera.jitter, [0.002, -0.004]);
        assert_eq!(camera.projection[2][0], 0.0);
        assert_eq!(camera.scale, [1.2, 2.1]);
        assert_eq!(camera.jitter_pixels([1000, 500]), [-1.0, -1.0]);
        let mut flat = words([0.0; 2], [0.0; 3]);
        flat[16 + 11] = 1.0f32.to_bits();
        assert!(Camera::of_words(&flat).is_none(), "not a right-handed projection");
    }

    /// With no motion of the camera, a clip point maps to itself.
    #[test]
    fn a_camera_at_rest_reprojects_to_itself() {
        let camera = Camera::of_words(&words([0.0; 2], [4.0, 5.0, 6.0])).unwrap();
        let m = camera.clip_to_previous(&camera);
        let p = [0.3f32, -0.2, 0.05, 1.0];
        let q: [f32; 4] = std::array::from_fn(|c| (0..4).map(|k| p[k] * m[k][c]).sum());
        for i in 0..4 {
            assert!((q[i] / q[3] - p[i] / p[3]).abs() < 1e-4, "{q:?}");
        }
    }

    #[test]
    fn invert_gives_the_inverse() {
        let m = [[2.0f32, 0.0, 0.0, 0.0], [0.0, 4.0, 0.0, 0.0], [0.0, 0.0, 0.0, -1.0], [0.0, 0.0, 0.5, 0.0]];
        let i = invert(&m).unwrap();
        for r in 0..4 {
            for c in 0..4 {
                let v: f32 = (0..4).map(|k| m[r][k] * i[k][c]).sum();
                assert!((v - IDENTITY[r][c]).abs() < 1e-6);
            }
        }
        assert!(invert(&[[0.0; 4]; 4]).is_none());
    }
}
