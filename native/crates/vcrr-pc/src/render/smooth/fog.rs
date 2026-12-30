// SPDX-License-Identifier: GPL-3.0-or-later
// PengVIn 0.3.3 (868b0c8, external/fog), adapted for Direct3D 12 by upstream in upstream (3392ea7e).
//! Moving light reveals a four-pixel pattern where the engine combines new fog samples with earlier frames.
//! Filter the current light and transmittance in two passes. The engine's history stays intact.
use std::sync::Mutex;
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::super::engine::Pipe;
use super::super::passes::{Is, Pass, texture, turn_batch};
use super::super::rays;
use super::super::recorder::Recorder;
use super::super::records::Says;
use super::super::textures::{Tex, UNORDERED};
use super::{held, size};

/// The two full-image programs and the final tiled program, paired with their descriptor offsets.
const REBUILT: [(u64, u32); 3] = [(0xdb96_7f7b_25eb_a39a, 0), (0xe1a4_af1d_3785_a7ab, 0), (0x982f_3ccc_d5c0_4294, 1)];
/// Entries in table 1 for the full-image programs.
const DEPTH: u32 = 14;
const LIGHT: u32 = 21;
const CLEAR: u32 = 24;

const PROGRAM: &[u8] = include_bytes!("../../../shaders/fog_even.dxil");
const FORMATS: [DXGI_FORMAT; 2] = [DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R10G10B10A2_UNORM];

struct Between {
    size: [u32; 2],
    /// Light and transmittance after the horizontal pass.
    textures: [ID3D12Resource; 2],
}

struct Kept {
    pass: Option<Pass>,
    between: Option<Between>,
    /// Textures still in use by lists recorded before a resize.
    left: Vec<(Instant, Between)>,
}

// SAFETY: D3D12's objects are free-threaded.
unsafe impl Send for Kept {}

static KEPT: Mutex<Kept> = Mutex::new(Kept { pass: None, between: None, left: Vec::new() });

/// Descriptor offset for a dispatch that finishes fog reconstruction.
pub(super) fn after(hash: u64) -> Option<u32> {
    REBUILT.iter().find(|(of, _)| *of == hash).map(|(_, moved)| *moved)
}

/// Check the resources before ending the engine list or creating filter resources.
pub(super) fn fits(light: &Tex, clear: &Tex, depth: &Tex) -> Result<(), String> {
    let of = size(light);
    if size(clear) != of || size(depth) != of {
        return Err(format!("its light is {of:?}, what is seen through it {:?}, its depth {:?}", size(clear), size(depth)));
    }
    if depth.id == light.id || depth.id == clear.id || light.id == clear.id {
        return Err("fog bindings must refer to three separate textures".into());
    }
    // Pass binds single-slice Texture2D views directly on the resources.
    let as_is = |t: &Tex, format: u32, written: bool| {
        t.title.dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D.0 as u32
            && t.title.slices() == 1
            && t.title.samples == 1
            && t.flags & D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE.0 as u32 == 0
            && (!written || t.flags & UNORDERED != 0)
            && t.view_format(format, written, 0) == Some(format)
    };
    if !(as_is(light, 42, true) && as_is(clear, 24, true) && as_is(depth, 41, false)) {
        return Err("incompatible texture formats, dimensions or access flags".into());
    }
    Ok(())
}

/// Record both passes and return all textures to their original layout.
pub(super) fn record(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList7,
    light: &Tex,
    clear: &Tex,
    depth: &Tex,
    through: impl Fn(Instant) -> bool,
) -> Result<(), String> {
    let size = size(light);
    let mut kept = held(&KEPT);
    let kept = &mut *kept;
    // A resize can leave earlier lists in flight. Only release their textures once those lists finish.
    kept.left.retain(|(since, _)| !through(*since));
    if kept.between.as_ref().is_some_and(|b| b.size != size) {
        kept.left.extend(kept.between.take().map(|b| (Instant::now(), b)));
    }
    if kept.between.is_none() {
        let [a, b] = FORMATS.map(|f| texture(device, size, f));
        kept.between = Some(Between { size, textures: [a?, b?] });
    }
    if kept.pass.is_none() {
        kept.pass = Some(Pass::new(device, PROGRAM, 2, 3, 2)?);
    }
    let (Some(pass), Some(Between { textures: between, .. })) = (&mut kept.pass, &kept.between) else { return Err("no program".into()) };
    let groups = size.map(|s| s.div_ceil(8));
    let theirs = [&light.resource, &clear.resource];
    let far = Some((&depth.resource, DXGI_FORMAT_R32_FLOAT));
    let with = |of: [_; 2]| [(of[0], FORMATS[0]), (of[1], FORMATS[1])];
    let ours = [&between[0], &between[1]];

    use Is::{Home, Read, Written};
    turn_batch(list, &[(ours[0], Home, Written), (ours[1], Home, Written)]);
    let [a, b] = with(theirs);
    pass.run(device, list, &[1, 0], &[Some(a), Some(b), far], &with(ours), groups);

    turn_batch(list, &[(ours[0], Written, Read), (ours[1], Written, Read), (theirs[0], Home, Written), (theirs[1], Home, Written)]);
    let [a, b] = with(ours);
    pass.run(device, list, &[0, 1], &[Some(a), Some(b), far], &with(theirs), groups);

    turn_batch(list, &[(ours[0], Read, Home), (ours[1], Read, Home), (theirs[0], Written, Home), (theirs[1], Written, Home)]);
    Ok(())
}

impl Recorder {
    /// Filter the fog that the engine just reconstructed.
    ///
    /// # Safety
    /// As [`Recorder::smooth`].
    pub(super) unsafe fn even_fog(&mut self, pipe: Pipe, moved: u32) -> Result<(), String> {
        let r = self.shared();
        let mut seen = |entry: u32| {
            // SAFETY: the caller's.
            match unsafe { self.says(pipe, 1, entry + moved) } {
                Some(Says::Shader { resource, .. } | Says::Unordered { resource, .. }) => r.textures.get(resource.object),
                _ => None,
            }
        };
        let light = seen(LIGHT).ok_or("its light is not found")?;
        let clear = seen(CLEAR).ok_or("how much is seen through it is not found")?;
        let depth = seen(DEPTH).ok_or("how far away things are is not found")?;
        fits(&light, &clear, &depth)?;
        let textures = [light, clear, depth];
        let mut done = None;
        // SAFETY: the dispatch is complete and the textures stay alive through recording.
        unsafe {
            self.aside(&textures, |list| {
                let [light, clear, depth] = &textures;
                rays::barrier(list);
                done = Some(record(&r.device, list, light, clear, depth, |when| r.lists.through(when)));
            })
        };
        done.unwrap_or_else(|| Err("there is no list".into()))
    }
}
