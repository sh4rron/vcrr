//! Optional title-side path tracing. Register once during engine startup, before
//! render::install replaces dispatch, flush and command-list acquisition.
//! Adapted from upstream v0.9.0, GPL-3.0-or-later

mod frontdoor;
mod lights;
mod probe_resolve;
mod scene_hook;
mod sites;
#[cfg(test)]
mod tests;

use super::{image, patch_pair::SavedPatch};
use crate::title::get as read;
use sites::*;
use std::sync::OnceLock;

/// Title addresses only. The renderer must translate, refresh and retain the
/// corresponding allocations before submitting GPU work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PinnedHitScene {
    pub generation: u64,
    pub reset_epoch: u64,
    pub tlas_roots: [u64; 2],
    pub hit_records_title_va: u64,
    pub hit_records_bytes: u64,
    pub hit_record_count: u16,
    pub ring_index: u32,
    pub material_table_title_va: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KeyLight {
    pub direction: [f32; 3],
    pub radiance: [f32; 3],
    pub is_sun: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LightRecord {
    pub pos_radius: [f32; 4],
    pub dir_cos_outer: [f32; 4],
    pub basis_inv_width: [f32; 4],
    pub rgb_intensity: [f32; 4],
    pub clip_plane: [f32; 4],
    pub meta: [u32; 4],
}
const _: () = assert!(size_of::<LightRecord>() == 96);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MaterialFrame {
    pub viewport: u32,
    pub render_id: u64,
    pub size: [u32; 2],
    pub ids: [usize; 3], // depth, coat, flags
    pub handles: [u64; 2],
    pub index: u32,
}

/// Resource identities exempt from reuse while the backend reads them.
/// Stable slots, with zero for absent/disabled resources.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TargetIds {
    pub guides: [usize; 3],
    pub wet: [usize; 4],
    pub lit: [usize; 3],
    pub outputs: [usize; 2],
    pub history: [usize; 13],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PtWorkMode {
    pub lighting: [bool; 2], // indirect, sun
    pub materials: bool,
    pub uncapped_lights: bool,
    pub hit_records: bool,
    pub real_bounce: bool,
    pub retire_probes: bool,
    pub full_estimator: bool,
    pub reservoirs: bool,
    pub radiance_cache: bool,
    pub live_irradiance_cache: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scene {
    pub handles: [u64; 2],
    pub roots: [u64; 2],
    pub near_radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Camera {
    pub matrix: [[f32; 4]; 4],
    pub near: f32,
    pub far: f32,
    pub fov_degrees: f32,
    pub aspect: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LiveExposure {
    pub view_handle: u64,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    pub viewport: u32,
    pub render_id: u64,
    pub jitter: [f32; 2],
    pub size: [u32; 2],
    pub camera: Camera,
    pub key: Option<KeyLight>,
    pub scene: Option<Scene>,
    pub hit: Option<PinnedHitScene>,
    pub exposure: Option<LiveExposure>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LightingFrame {
    pub frame: Frame,
    pub ids: [usize; 4],   // depth, normal, stock, output
    pub handles: [u64; 2], // stock, output
    pub is_sun: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ProbeFrame {
    pub frame: Frame,
    pub half_size: Option<[u32; 2]>,
    pub history_parities: [usize; 2],
    pub read_ids: [usize; 5], // depth, normal, stencil, reserved, albedo
    // signed depth, metadata, oct normals, specular history and spatial,
    // translucent, diffuse, half-resolution
    pub write_ids: [usize; 8],
}

/// Synchronous callbacks on the title recording thread. Command lists, views
/// and addresses are borrowed for that call only. Implementations must not
/// unwind or call back into title code. False means no replacement was written.
pub(crate) trait PtBackend: Send + Sync {
    /// Startup profile switch. Off must always return false. Changing the
    /// installed profile requires restarting the title.
    fn is_active(&self) -> bool;
    fn work_mode(&self) -> PtWorkMode;
    fn current_epoch(&self) -> u64;
    fn reset(&self);
    fn targets(&self, size: [u32; 2], ids: TargetIds);
    fn publish_lights(
        &self,
        records: &mut Vec<LightRecord>,
        origin: [f32; 3],
        generation: u64,
        sources: usize,
    );
    fn second_collector(&self) {}
    fn begin(&self, viewport: u32);
    fn before_masks(&self, command: usize, material: &MaterialFrame) -> bool;
    fn after_masks(&self, command: usize, material: &MaterialFrame);
    /// A depth-only frame has command 0 and no coat or flags.
    fn material(&self, command: usize, material: &MaterialFrame) -> bool;
    fn lighting_policy(&self, render_id: u64, key: Option<KeyLight>) -> [bool; 2];
    fn lighting(&self, command: usize, input: &LightingFrame) -> bool;
    fn lighting_fallback(&self, command: usize, input: &LightingFrame) -> bool;
    /// Optional retained copy when the title has not published a fresh ring slot.
    fn pinned_hit_scene(&self) -> Option<PinnedHitScene> {
        None
    }
    /// Success commits all three probe passes, including every history write.
    fn resolve_probes(&self, command: usize, input: &ProbeFrame) -> bool;
    fn clear_histories(
        &self,
        command: usize,
        size: [u32; 2],
        half_size: Option<[u32; 2]>,
        far: f32,
        ids: [usize; 6],
    ) -> bool;
    fn cancel_reuse(&self, viewport: u32);
}

struct Runtime {
    base: usize,
    backend: &'static dyn PtBackend,
}
static INSTALLED: OnceLock<Runtime> = OnceLock::new();

fn runtime() -> &'static Runtime {
    // Only reachable from successfully installed branches after startup.
    INSTALLED
        .get()
        .expect("PT hooks published before title startup")
}

unsafe fn global(rva: usize) -> usize {
    unsafe { read(runtime().base + rva) }
}

unsafe fn call(rva: usize) {
    let original: unsafe extern "system" fn() =
        unsafe { std::mem::transmute(runtime().base + rva) };
    unsafe { original() };
}

#[derive(Clone, Copy)]
struct Edit {
    at: usize,
    old: [u8; 5],
    hook: usize,
}

impl Edit {
    fn branch(at: usize, dst: usize, hook: usize, opcode: u8) -> Self {
        let mut old = [opcode; 5];
        old[1..].copy_from_slice(&(dst as i32 - at as i32 - 5).to_le_bytes());
        Self { at, old, hook }
    }

    unsafe fn apply(self, base: usize) -> Result<(), String> {
        let at = base + self.at;
        // SAFETY: preflight checked every branch and its destination. The only
        // non-branch dedicates the material flags texture for its full lifetime.
        unsafe {
            match self.old[0] {
                0xe8 => vcrr_loader::call_site(at, &self.old, self.hook),
                0xe9 => vcrr_loader::jmp_site(at, &self.old, self.hook),
                0xb9 => vcrr_loader::patch(at, &self.old, &[0xb9, 0, 0, 0, 0]),
                _ => unreachable!(),
            }
        }
        .map_err(|e| e.to_string())
    }
}

#[rustfmt::skip]
fn edits() -> [Edit; 17] {
    use frontdoor as f;
    macro_rules! call_site {
        ($at:literal, $dst:ident, $hook:path) => {
            Edit::branch($at, $dst, $hook as *const () as usize, 0xe8)
        };
    }
    [
        Edit::branch(0x3563140, CREATE_GUIDES, f::create as *const () as usize, 0xe9),
        call_site!(0x56fef0c, CREATE_GUIDES, f::create),
        call_site!(0x355cb6e, DESTROY_GUIDES, f::destroy),
        call_site!(0x28ef664, CLIP_JITTER, f::jitter),
        call_site!(0x35d999c, DISPATCH, f::masks),
        call_site!(0x15b5826, MASK_PASS, f::mask_pass),
        call_site!(0x15b6333, FIRST_GATHER, probe_resolve::first),
        call_site!(0x15b6338, SECOND_GATHER, probe_resolve::second),
        call_site!(0x15b633d, TEMPORAL, probe_resolve::temporal),
        call_site!(0x15b6596, LIGHTING, f::lighting),
        call_site!(0x20667b, INDIRECT_VIEW, f::indirect_view),
        call_site!(0x35db817, INDIRECT_VIEW, f::indirect_transition),
        call_site!(0x1d9615, SUN_BIND, f::sun_bind),
        call_site!(0x35dbf42, SUN_TARGET, f::sun_target),
        call_site!(0xf7e60, COLLECTOR, lights::collector),
        call_site!(0x229e3c, COLLECTOR, lights::second_collector),
        Edit { at: 0xcd17a0, old: [0xb9, 0x46, 0, 0x55, 0], hook: 0 },
    ]
}

fn mismatch(edits: &[Edit], mut matches: impl FnMut(usize, &[u8]) -> bool) -> Option<usize> {
    GUARDS
        .iter()
        .copied()
        .chain(edits.iter().map(|e| (e.at, e.old.as_slice())))
        .find_map(|(rva, code)| (!matches(rva, code)).then_some(rva))
}

/// No title thread can run between the first write and publication. A refused
/// loader write leaves that site alone. Restore all earlier sites in reverse,
/// including on a late failure of the lifetime patch.
unsafe fn apply_all(
    base: usize,
    edits: &[Edit],
    mut write: impl FnMut(Edit) -> Result<(), String>,
) -> Result<bool, String> {
    if let Some(rva) = mismatch(edits, |rva, code| image::matches(base, rva, code)) {
        tracing::warn!(
            "PT: unexpected or unreadable retail bytes at title+{rva:#x}, keeping original code"
        );
        return Ok(false);
    }
    for (i, &edit) in edits.iter().enumerate() {
        if let Err(why) = write(edit) {
            tracing::warn!(
                "PT: write at title+{:#x} refused: {why}, restoring original code",
                edit.at
            );
            let mut failure = None;
            for prior in edits[..i].iter().rev() {
                let saved = SavedPatch {
                    addr: base + prior.at,
                    orig: prior.old.to_vec(),
                };
                if let Err(error) = unsafe { saved.restore() } {
                    tracing::error!("PT: rollback failed at title+{:#x}: {error}", prior.at);
                    failure = Some(error);
                }
            }
            return match failure {
                Some(error) => Err(format!(
                    "PT: cannot safely start after failed rollback: {error}"
                )),
                None => Ok(false),
            };
        }
    }
    Ok(true)
}

/// # Safety
/// Call on the single startup thread with the hash-verified, idle title image,
/// before renderer hooks are applied. Propagate an error to abort startup.
pub(crate) unsafe fn install(base: usize, backend: &'static dyn PtBackend) -> Result<(), String> {
    if !backend.is_active() {
        return Ok(());
    }
    if crate::title::BUILD != image::BUILD || base == 0 || base.checked_add(image::BYTES).is_none()
    {
        tracing::warn!("PT: invalid retail image, keeping original code");
        return Ok(());
    }
    if INSTALLED.get().is_some() {
        tracing::warn!("PT: engine hooks already installed");
        return Ok(());
    }
    // SAFETY: startup is single threaded and the loader checks the bytes again.
    if unsafe { apply_all(base, &edits(), |edit| edit.apply(base)) }? {
        INSTALLED
            .set(Runtime { base, backend })
            .map_err(|_| "PT: concurrent installation")?;
        tracing::info!("PT: installed verified retail engine hooks");
    }
    Ok(())
}

// Keep the registration signature checked independently of the renderer.
// This compile-time contract installs nothing and emits no startup callback.
const _: unsafe fn(usize, &'static dyn PtBackend) -> Result<(), String> = install;
