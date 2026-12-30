//! Frame Warp by programs of our own (`shaders/warp_own.hlsl`), on any card. A turn about the eye needs the picture alone; with an eye that moves too,
//! as in the first person, each thing goes as far as its depth says.
//!
//! What a turn brings into view shows the picture before where that had it, else the edge mirrored and blurred. What comes into view behind something
//! near is kept in a picture half as large, from frame to frame. From VCRR's `crates/vcrr-gpu/src/framewarp.rs` (GPL-3.0-or-later).
use std::sync::Arc;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::super::generate::{self, Inputs, Lie, View, turn};
use super::super::passes::{self, Pass, Seen};
use super::{ConsumedInput, Keeps, Picture, floats, part};

const WORDS: usize = 56;
/// The shader's flags.
const INVERTED: u32 = 1;
const HISTORY: u32 = 2;
const BEHIND: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;
const NUMBERS: DXGI_FORMAT = DXGI_FORMAT_R32_UINT;

/// Another camera for a picture.
#[derive(Clone, Copy)]
pub(super) struct Target {
    pub(super) view: View,
    /// The eye moves, or things nearer than others are to stay before them.
    pub(super) deep: bool,
    /// When the frame before read its camera, as the one that foretold this knows it.
    pub(super) before: u64,
}

/// The programs, in the order they run.
pub(super) struct Programs {
    turn: Pass,
    behind: Pass,
    clear: Pass,
    reach: Pass,
    whose: Pass,
    moved: Pass,
}

impl Programs {
    pub(super) fn new(device: &ID3D12Device) -> Result<Programs, String> {
        let of = |code, reads, writes| Pass::new(device, code, WORDS as u32, reads, writes);
        Ok(Programs {
            turn: of(include_bytes!("../../../shaders/warp_own_turn.dxil"), 2, 1)?,
            behind: of(include_bytes!("../../../shaders/warp_own_behind.dxil"), 3, 1)?,
            // (It reads nothing; a table has at least one.)
            clear: of(include_bytes!("../../../shaders/warp_own_clear.dxil"), 1, 2)?,
            reach: of(include_bytes!("../../../shaders/warp_own_reach.dxil"), 1, 1)?,
            whose: of(include_bytes!("../../../shaders/warp_own_whose.dxil"), 1, 2)?,
            moved: of(include_bytes!("../../../shaders/warp_own_moved.dxil"), 3, 3)?,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Layout {
    size: [u32; 2],
    format: DXGI_FORMAT,
    render: [u32; 2],
    deep: bool,
}

/// Ours for pictures of one layout, at home between lists.
struct Made {
    layout: Layout,
    /// The picture as it came, and the one before it.
    bare: [ID3D12Resource; 2],
    output: ID3D12Resource,
    deep: Option<Deep>,
}

struct Deep {
    /// What was seen behind things, now and before.
    behind: [ID3D12Resource; 2],
    /// How near what reaches a place is, and which one it is.
    keys: ID3D12Resource,
    whose: ID3D12Resource,
}

// SAFETY: D3D12's objects are free-threaded.
unsafe impl Send for Made {}
// SAFETY: as above.
unsafe impl Sync for Made {}

impl Made {
    fn new(device: &ID3D12Device, layout: Layout) -> Result<Made, String> {
        let Layout { size, format, render, deep } = layout;
        let bare = || generate::texture(device, &generate::plain(size, format, D3D12_RESOURCE_FLAG_NONE));
        let deep = if deep {
            let behind = || passes::texture(device, render.map(|n| n.div_ceil(2)), BEHIND);
            let numbers = || passes::texture(device, render, NUMBERS);
            Some(Deep { behind: [behind()?, behind()?], keys: numbers()?, whose: numbers()? })
        } else {
            None
        };
        Ok(Made { layout, bare: [bare()?, bare()?], output: passes::texture(device, size, format)?, deep })
    }
}

/// The picture before: which of the two it is in, how it was seen, and what had been taken of the mouse and the stick.
#[derive(Clone, Copy)]
struct Before {
    at: usize,
    view: View,
    consumed: ConsumedInput,
    inverted: bool,
}

#[derive(Default)]
pub(super) struct Own {
    programs: Option<Programs>,
    made: Option<Arc<Made>>,
    before: Option<Before>,
}

fn words(from: &View, to: &View, before: &View, layout: &Layout, flags: u32) -> [u32; WORDS] {
    let mut words = [0; WORDS];
    let matrices = [to.to(from), from.to(to), to.to(before)].map(|m| floats(&m));
    words.iter_mut().zip(matrices.iter().flatten()).for_each(|(w, v)| *w = v.to_bits());
    let ([w, h], [rw, rh]) = (layout.size, layout.render);
    let [a, b] = [-from.to_clip[2][2], from.to_clip[3][2]].map(|v| (v as f32).to_bits());
    words[48..].copy_from_slice(&[w, h, rw, rh, flags, a, b, 0]);
    words
}

impl Own {
    /// Programs that were made ahead.
    pub(super) fn has(&mut self, programs: Option<Programs>) {
        self.programs = programs;
    }

    /// What it holds goes with the last list that uses it.
    pub(super) fn let_go(&mut self) {
        (self.made, self.before) = (None, None);
    }

    /// Records how `picture` is seen by `to`, into `into`, which has its size and format, is at home and may be the picture itself.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &mut self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList7,
        picture: Picture,
        inputs: &Inputs,
        drawn: &View,
        to: &Target,
        reset: bool,
        into: &ID3D12Resource,
        keeps: &mut Keeps,
    ) -> Result<(), String> {
        let depth = &inputs.copies.depth;
        // SAFETY: a plain question.
        let desc = unsafe { depth.GetDesc() };
        let layout = Layout { size: picture.size, format: picture.format, render: inputs.said.render, deep: to.deep };
        if layout.size.contains(&0) || layout.render.contains(&0) || u64::from(layout.render[0]) > desc.Width || layout.render[1] > desc.Height {
            return Err(format!("a picture of {:?} with a depth of {:?} in {} x {}", layout.size, layout.render, desc.Width, desc.Height));
        }
        if self.programs.is_none() {
            self.programs = Some(Programs::new(device)?);
        }
        if self.made.as_ref().is_none_or(|m| m.layout != layout) {
            self.let_go();
            self.made = Some(Arc::new(Made::new(device, layout)?));
            tracing::info!("Frame Warp: our own programs are ready for {layout:?}");
        }
        let (Some(run), Some(made)) = (&mut self.programs, &self.made) else { return Err("nothing is made".into()) };
        keeps.push(Box::new((made.clone(), inputs.copies.clone())));
        let before = self.before.filter(|b| !reset && b.consumed.compatible(inputs.consumed) && b.consumed.frame_ns == to.before && b.inverted == inputs.said.inverted);
        let now = before.map_or(0, |b| 1 - b.at);
        let old = 1 - now;
        let seen_before = before.map_or(*drawn, |b| b.view);
        let flags = if inputs.said.inverted { INVERTED } else { 0 } | if before.is_some() { HISTORY } else { 0 };
        let groups = |size: [u32; 2]| size.map(|n| n.div_ceil(16));
        let bare: Seen = (&made.bare[now], layout.format);
        let output: Seen = (&made.output, layout.format);
        let as_drawn = Some((depth, passes::plain(desc.Format)));
        let turned = words(drawn, &to.view, &seen_before, &layout, flags);
        // SAFETY: an open list of ours; the pictures are at home, and all that it names is kept until it has run. The lists run in order, so what one of
        // them leaves for the next is there.
        unsafe {
            turn(list, &[bare.0], Lie::Home, Lie::CopiedInto);
            part(list, picture.texture, bare.0, layout.size, 0);
            turn(list, &[bare.0], Lie::CopiedInto, Lie::Read);
            turn(list, &[output.0], Lie::Home, Lie::Written);
            if let Some(Deep { behind, keys, whose }) = &made.deep {
                let still = words(drawn, drawn, &seen_before, &layout, flags);
                let kept = [Some(bare), as_drawn, Some((&behind[old], BEHIND))];
                let numbers = [(keys, NUMBERS), (whose, NUMBERS)];
                turn(list, &[depth, &behind[old]], Lie::Home, Lie::Read);
                turn(list, &[&behind[now], keys, whose], Lie::Home, Lie::Written);
                run.behind.run(device, list, &still, &kept, &[(&behind[now], BEHIND)], groups(layout.render.map(|n| n.div_ceil(2))));
                run.clear.run(device, list, &turned, &[None], &numbers, groups(layout.render));
                turn(list, &[keys, whose], Lie::Written, Lie::Written);
                run.reach.run(device, list, &turned, &[as_drawn], &numbers[..1], groups(layout.render));
                turn(list, &[keys], Lie::Written, Lie::Written);
                run.whose.run(device, list, &turned, &[as_drawn], &numbers, groups(layout.render));
                turn(list, &[keys, whose], Lie::Written, Lie::Written);
                run.moved.run(device, list, &turned, &kept, &[output, numbers[0], numbers[1]], groups(layout.size));
                turn(list, &[depth, &behind[old]], Lie::Read, Lie::Home);
                turn(list, &[&behind[now], keys, whose], Lie::Written, Lie::Home);
            } else {
                let earlier: Seen = (&made.bare[old], layout.format);
                turn(list, &[earlier.0], Lie::Home, Lie::Read);
                run.turn.run(device, list, &turned, &[Some(bare), Some(earlier)], &[output], groups(layout.size));
                turn(list, &[earlier.0], Lie::Read, Lie::Home);
            }
            turn(list, &[bare.0], Lie::Read, Lie::Home);
            turn(list, &[output.0], Lie::Written, Lie::Home);
            turn(list, &[into], Lie::Home, Lie::CopiedInto);
            part(list, output.0, into, layout.size, 0);
            turn(list, &[into], Lie::CopiedInto, Lie::Home);
        }
        self.before = Some(Before { at: now, view: *drawn, consumed: inputs.consumed, inverted: inputs.said.inverted });
        Ok(())
    }
}

#[cfg(test)]
#[path = "own_tests.rs"]
mod tests;
