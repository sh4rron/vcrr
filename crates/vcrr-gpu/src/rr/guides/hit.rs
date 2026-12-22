//! Where the reflection trace's hit distances are, frame by frame: the trace's distance and ray
//! word textures with the camera it traced for, noted where it runs ([`note`]), and found again
//! for an upscaling of the same depth texture, size and jitter ([`take`]).
//!
//! The card checks the frame: a clock buffer gets the frame's number at each present
//! ([`present`]), and each route's stamp buffer gets the clock's value, a 1 and the trace's jitter
//! right after the trace ([`mark`]). The distance pass reads both and takes the distances only
//! where the stamp is of this frame and of the upscaling's jitter.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R16G16_FLOAT, DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R32G8X24_TYPELESS, DXGI_SAMPLE_DESC};
use windows::core::Interface;

use super::Camera;
use crate::host::{HostList, transition};
use crate::resource::{self, Held};

struct Route {
    resources: [usize; 2],
    serials: [u64; 2],
    depth_serial: u64,
    render: [u32; 2],
    views: VecDeque<(u64, Camera)>,
    stamp: ID3D12Resource,
}

// SAFETY: D3D12 resources are free-threaded; reached under `ROUTES`' lock.
unsafe impl Send for Route {}

/// A route found for an upscaling: the trace's distance and ray word textures, its camera of
/// the upscaling's jitter, and its stamp and the clock.
pub(crate) struct Matched {
    pub resources: [Held; 2],
    pub view: Option<Camera>,
    pub stamp: [ID3D12Resource; 2],
}

static ROUTES: Mutex<VecDeque<Route>> = Mutex::new(VecDeque::new());

struct Clock(Option<ID3D12Resource>);
// SAFETY: a free-threaded D3D12 buffer, made once.
unsafe impl Send for Clock {}
// SAFETY: as above.
unsafe impl Sync for Clock {}
static CLOCK: OnceLock<Clock> = OnceLock::new();

/// A 16-byte buffer of ours, in common state.
fn buffer(device: &ID3D12Device) -> Option<ID3D12Resource> {
    let mut buffer = None;
    // SAFETY: a committed buffer with a complete description.
    unsafe {
        device
            .CreateCommittedResource(
                &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
                D3D12_HEAP_FLAG_NONE,
                &D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                    Width: 16,
                    Height: 1,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                    ..Default::default()
                },
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut buffer,
            )
            .ok()?;
    }
    buffer
}

fn write(list: &ID3D12GraphicsCommandList2, target: &ID3D12Resource, offset: u64, values: &[u32]) {
    debug_assert!((offset as usize + values.len() * 4) <= 16 && values.len() <= 4);
    // SAFETY: the caller records on an open list with the live buffer in copy-destination state.
    unsafe {
        let at = target.GetGPUVirtualAddress() + offset;
        let mut words = [D3D12_WRITEBUFFERIMMEDIATE_PARAMETER::default(); 4];
        for (i, &value) in values.iter().enumerate() {
            words[i] = D3D12_WRITEBUFFERIMMEDIATE_PARAMETER { Dest: at + 4 * i as u64, Value: value };
        }
        list.WriteBufferImmediate(values.len() as u32, words.as_ptr(), None);
    }
}

/// At each present, on its list: the clock gets the frame's number.
pub(crate) fn present(list: &HostList, frame: u64) {
    let Some(Clock(Some(clock))) = CLOCK.get() else { return };
    let Ok(list2) = list.list.cast::<ID3D12GraphicsCommandList2>() else { return };
    let common = D3D12_RESOURCE_STATE_COMMON;
    let dest = D3D12_RESOURCE_STATE_COPY_DEST;
    // SAFETY: the present's list follows the title's submitted lists; the clock rests in common.
    unsafe { list.list.ResourceBarrier(&[transition(clock, common, dest)]) };
    write(&list2, clock, 0, &[frame as u32]);
    // SAFETY: the clock back in common before another list uses it.
    unsafe { list.list.ResourceBarrier(&[transition(clock, dest, common)]) };
    list.keep(clock);
}

/// After the trace: the route's stamp gets the clock's value, a 1 and the trace's jitter.
fn mark(list: &ID3D12GraphicsCommandList, stamp: &ID3D12Resource, clock: &ID3D12Resource, jitter: [f32; 2]) -> bool {
    let Ok(list2) = list.cast::<ID3D12GraphicsCommandList2>() else { return false };
    let common = D3D12_RESOURCE_STATE_COMMON;
    let dest = D3D12_RESOURCE_STATE_COPY_DEST;
    let source = D3D12_RESOURCE_STATE_COPY_SOURCE;
    // SAFETY: the trace precedes the copies; every list leaves both buffers in common.
    unsafe {
        list.ResourceBarrier(&[transition(stamp, common, dest), transition(clock, common, source)]);
        list.CopyBufferRegion(stamp, 0, clock, 0, 4);
        write(&list2, stamp, 4, &[1, jitter[0].to_bits(), jitter[1].to_bits()]);
        list.ResourceBarrier(&[transition(stamp, dest, common), transition(clock, source, common)]);
    }
    true
}

/// The trace ran on `list`: its distances (`distance`, R16G16 float), ray words (`owners`, R32
/// uint) and the depth it traced from, the title's textures, with its 480 bytes of view
/// constants; `viewport`: the trace's viewport where it is a draw.
pub(crate) fn note(list: &HostList, distance: usize, owners: usize, depth: usize, viewport: Option<[f32; 2]>, constants: &[u8; 480]) {
    let resources = [distance, owners];
    let [Some(distance), Some(owners), Some(depth)] =
        [distance, owners, depth].map(|p| resource::host_copy_made(p as crate::object::This))
    else {
        return;
    };
    let render = if let Some(viewport) = viewport {
        viewport.map(|extent| extent.round() as u32)
    } else {
        // SAFETY: the title's bound textures have live host copies.
        let [distance, owners, depth] = [&distance, &owners, &depth].map(|r| unsafe { r.texture.GetDesc() });
        let valid = [(distance, DXGI_FORMAT_R16G16_FLOAT), (owners, DXGI_FORMAT_R32_UINT), (depth, DXGI_FORMAT_R32G8X24_TYPELESS)]
            .into_iter()
            .all(|(desc, format)| {
                desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
                    && desc.Format == format
                    && desc.SampleDesc.Count == 1
                    && desc.DepthOrArraySize == 1
            });
        let Ok(width) = u32::try_from(depth.Width) else { return };
        let render = [width, depth.Height];
        let Ok(width) = u32::try_from(distance.Width) else { return };
        let grid = [width, distance.Height];
        if !valid
            || owners.Width != distance.Width
            || owners.Height != distance.Height
            || (grid != render && grid != render.map(|pixels| pixels.div_ceil(2)))
        {
            return;
        }
        render
    };
    let Some(view) = Camera::of_bytes(constants) else { return };
    let Some(device) = crate::host::host().map(|host| &host.device) else { return };
    let Clock(Some(clock)) = CLOCK.get_or_init(|| Clock(buffer(device))) else { return };
    let frame = crate::queue::presented() + 1;
    let serials = [distance.serial, owners.serial];
    let stamp = {
        let mut routes = ROUTES.lock().unwrap_or_else(|e| e.into_inner());
        routes.retain(|route| !route.views.back().is_some_and(|(last, _)| frame.saturating_sub(*last) > 8));
        let i = match routes
            .iter()
            .position(|route| route.serials == serials && route.depth_serial == depth.serial && route.render == render)
        {
            Some(i) => i,
            None => {
                if routes.len() == 16 {
                    return;
                }
                let Some(stamp) = buffer(device) else { return };
                routes.push_back(Route { resources, serials, depth_serial: depth.serial, render, views: VecDeque::new(), stamp });
                routes.len() - 1
            }
        };
        let route = &mut routes[i];
        if route.views.back() != Some(&(frame, view)) {
            if route.views.len() == 8 {
                route.views.pop_front();
            }
            route.views.push_back((frame, view));
        }
        route.stamp.clone()
    };
    if mark(&list.list, &stamp, clock, view.jitter_pixels(render)) {
        list.keep(&stamp);
        list.keep(clock);
        super::said_once!(info, "Ray Reconstruction guides: reflection trace inputs noted");
    }
}

/// The route of an upscaling at frame `frame` of the title's depth texture `depth`, `jitter`
/// pixels and size `render`.
pub(crate) fn take(_list: &HostList, frame: u64, depth: usize, jitter: [f32; 2], render: [u32; 2]) -> Option<Matched> {
    let Clock(Some(clock)) = CLOCK.get()? else { return None };
    let depth = resource::host_copy_made(depth as crate::object::This)?;
    let routes = ROUTES.lock().unwrap_or_else(|e| e.into_inner());
    let jitter_matches = |view: &Camera| {
        let pixels = view.jitter_pixels(render);
        (0..2).all(|axis| (pixels[axis] - jitter[axis]).abs() < 0.015)
    };
    let view_for = |route: &Route| {
        route
            .views
            .iter()
            .rev()
            .find(|(seen, view)| {
                (frame.saturating_sub(super::FRESH_FRAMES)..=frame.saturating_add(4)).contains(seen) && jitter_matches(view)
            })
            .map(|(_, view)| *view)
    };
    // A rebind may leave an old and a new route of the same depth and size for a moment: the
    // one whose jitter matches this frame first, then the one seen last.
    let route = routes
        .iter()
        .filter(|route| route.depth_serial == depth.serial && route.render == render)
        .max_by_key(|route| (view_for(route).is_some(), route.views.back().map_or(0, |(seen, _)| *seen)))?;
    let view = view_for(route);
    let [Some(distance), Some(owners)] = route.resources.map(resource::held_texture) else { return None };
    let [Some(distance_copy), Some(owners_copy)] =
        [distance.get(), owners.get()].map(resource::host_copy_made)
    else {
        return None;
    };
    if route.serials != [distance_copy.serial, owners_copy.serial] {
        return None;
    }
    Some(Matched { resources: [distance, owners], view, stamp: [route.stamp.clone(), clock.clone()] })
}
