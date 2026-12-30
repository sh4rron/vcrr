//! Keep both halves of each probe history alive. Only a successful full
//! replacement can retire the three consecutive stock probe dispatches.
//! Adapted from upstream v0.9.0, GPL-3.0-or-later

use super::{ProbeFrame, PtWorkMode, call, frontdoor::*, global, runtime, sites::*};
use std::cell::Cell;
use std::sync::atomic::{
    AtomicBool,
    Ordering::{AcqRel, Release},
};

pub(super) const HISTORY_TARGETS: [usize; 13] = [
    TRANSLUCENT,
    TRANSLUCENT + 8,
    SIGNED_DEPTH,
    SIGNED_DEPTH + 8,
    OCT_NORMAL,
    OCT_NORMAL + 8,
    META,
    META + 8,
    HALF,
    HALF + 8,
    SPEC_HISTORY,
    SPEC_HISTORY + 8,
    SPEC_SPATIAL,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Key {
    pub ctx: usize,
    pub serial: u64,
    pub viewport: usize,
    pub epoch: u64,
}

impl Key {
    fn current() -> Option<Self> {
        let s = sample()?;
        Some(Self {
            ctx: context()?,
            serial: s.serial,
            viewport: s.viewport,
            epoch: s.epoch,
        })
    }
}

// The three calls are consecutive on one title thread. A changed context,
// reset, unexpected order or duplicate consumes the admission without reuse.
#[derive(Clone, Copy, Default)]
pub(super) struct Admission(Option<(Key, bool)>);

impl Admission {
    pub fn start(&mut self, key: Option<Key>) {
        self.0 = key.map(|key| (key, false));
    }

    pub fn take(&mut self, key: Option<Key>, temporal: bool) -> bool {
        let Some((expected, second_done)) = self.0.take() else {
            return false;
        };
        if key != Some(expected) || second_done != temporal {
            return false;
        }
        if !temporal {
            self.0 = Some((expected, true));
        }
        true
    }
}

thread_local! {
    static ADMITTED: Cell<Admission> = const { Cell::new(Admission(None)) };
}
static WAS_ADMITTED: AtomicBool = AtomicBool::new(false);

pub(super) fn reset() {
    ADMITTED.set(Admission::default());
    WAS_ADMITTED.store(false, Release);
}

pub(super) fn eligible(mode: PtWorkMode) -> bool {
    mode.retire_probes
        && mode.lighting[0]
        && mode.real_bounce
        && mode.full_estimator
        && mode.reservoirs
        && mode.radiance_cache
        && mode.live_irradiance_cache
}

// The full-resolution and half-resolution buffers use opposite parities.
// On the way back to stock, clear its read side, not the fresh PT writes.
pub(super) fn history_pairs(parity: usize, clear: bool) -> [(usize, usize); 6] {
    let index = if clear { parity } else { 1 - parity };
    let pair = |target: usize, uav: usize, i: usize| (target + 8 * i, uav + 8 * i);
    [
        pair(SIGNED_DEPTH, SIGNED_DEPTH_UAV, index),
        pair(META, META_UAV, index),
        pair(OCT_NORMAL, OCT_NORMAL_UAV, index),
        pair(TRANSLUCENT, TRANSLUCENT_UAV, index),
        pair(DIFFUSE, DIFFUSE_UAV, index),
        pair(HALF, HALF_UAV, 1 - index),
    ]
}

pub(super) unsafe fn matches_surface(target: usize, view: usize, size: [u32; 2]) -> bool {
    unsafe {
        resource(target) != 0
            && resource(target) == resource(view)
            && extent(target, true) == Some(size)
            && extent(view, false) == Some(size)
    }
}

struct Histories {
    views: [usize; 6],
    half: Option<[u32; 2]>,
}

unsafe fn histories(size: [u32; 2], parity: usize, clear: bool) -> Option<Histories> {
    unsafe {
        let oct = global(OCT_NORMAL + 8 * parity) != 0;
        let half = (global(HALF_ENABLED) != 0).then(|| size.map(|n| n.div_ceil(2)));
        let mut views = [0; 6];
        for (i, (target, uav)) in history_pairs(parity, clear).into_iter().enumerate() {
            if (i == 2 && !oct) || (i == 5 && half.is_none()) {
                continue;
            }
            let expected = if i == 5 { half? } else { size };
            let view = global(uav);
            if !usable(view) || !matches_surface(global(target), view, expected) {
                return None;
            }
            views[i] = view;
        }
        Some(Histories { views, half })
    }
}

unsafe fn preserve(ctx: usize, parity: usize, spec: usize) {
    unsafe {
        transition(ctx, global(RETAINED_VIEW + 8 * parity), READ);
        for rva in [RETAINED_A, RETAINED_B] {
            let t = global(rva);
            transition_range(ctx, backing(t), Some(t + 0x18), READ);
        }
        for rva in [RETAINED_X, RETAINED_Y, RETAINED_Z] {
            transition_range(ctx, global(rva + 8 * parity), None, READ);
        }
        if let Some(coat) = srv(global(COAT + 8 * spec)) {
            transition(ctx, coat, READ);
        }
    }
}

unsafe fn clear_stock() -> Option<bool> {
    let ctx = context()?;
    unsafe {
        let size = extent(global(DEPTH), true)?;
        let h = histories(size, parity(PARITY)?, true)?;
        for v in h.views {
            transition(ctx, v, WRITE);
        }
        Some(runtime().backend.clear_histories(
            open(ctx)?,
            size,
            h.half,
            65504.0,
            h.views.map(|v| resource(v)),
        ))
    }
}

unsafe fn dispatch(mode: PtWorkMode) -> Option<Key> {
    let backend = runtime().backend;
    if !mode.retire_probes || !layer_zero() {
        return None;
    }
    let s = sample()?;
    backend.cancel_reuse(s.viewport as u32);
    if !eligible(mode) || !unsafe { enabled() } {
        return None;
    }
    let ctx = context()?;
    // SAFETY: resolve and validate every view before touching tracking state.
    unsafe {
        let depth = global(DEPTH);
        let size = extent(depth, true)?;
        let reads = [
            srv(depth)?,
            srv(global(NORMAL))?,
            global(FLAGS_SRV),
            0,
            srv(global(ALBEDO)).unwrap_or(0),
        ];
        if reads[..3].contains(&0) || reads.iter().any(|&v| v != 0 && !usable(v)) {
            return None;
        }
        let p = parity(PARITY)?;
        let spec = parity(SPEC_PARITY)?;
        let h = histories(size, p, false)?;
        let [signed, meta, oct, translucent, diffuse, half] = h.views;
        let history = global(SPEC_HISTORY + 8 * spec);
        let spatial = global(SPEC_SPATIAL);
        if [history, spatial]
            .iter()
            .any(|&v| !usable(v) || extent(v, false) != Some(size))
        {
            return None;
        }
        let writes = [
            signed,
            meta,
            oct,
            history,
            spatial,
            translucent,
            diffuse,
            half,
        ];
        let (mut frame, exposure_view) = frame(s, size, key_light(), true, true);
        frame.hit = frame.hit.or_else(|| backend.pinned_hit_scene());
        if frame.exposure?.bytes < 8 || !frame.hit?.valid_for(frame.scene?.roots, s.epoch) {
            return None;
        }
        let input = ProbeFrame {
            frame,
            half_size: h.half,
            history_parities: [p, spec],
            read_ids: reads.map(|v| resource(v)),
            write_ids: writes.map(|v| resource(v)),
        };
        let key = Key {
            ctx,
            serial: s.serial,
            viewport: s.viewport,
            epoch: s.epoch,
        };
        if Key::current() != Some(key) {
            return None;
        }
        preserve(ctx, p, spec);
        for v in reads {
            transition(ctx, v, READ);
        }
        transition(ctx, exposure_view, READ);
        for v in writes {
            transition(ctx, v, WRITE);
        }
        backend.resolve_probes(open(ctx)?, &input).then_some(key)
    }
}

pub(super) unsafe extern "system" fn first() {
    let backend = runtime().backend;
    ADMITTED.set(Admission::default());
    if backend.is_active() {
        if let Some(key) = unsafe { dispatch(backend.work_mode()) } {
            let mut admission = Admission::default();
            admission.start(Some(key));
            ADMITTED.set(admission);
            WAS_ADMITTED.store(true, Release);
            return;
        }
        if layer_zero()
            && WAS_ADMITTED.swap(false, AcqRel)
            && unsafe { clear_stock() } != Some(true)
        {
            tracing::warn!("PT: could not clear probe histories on return to stock");
        }
    }
    unsafe { call(FIRST_GATHER) };
}

fn admitted(temporal: bool) -> bool {
    let mut state = ADMITTED.take();
    if state.0.is_none() {
        return false;
    }
    let skip = state.take(Key::current(), temporal);
    ADMITTED.set(state);
    skip
}

pub(super) unsafe extern "system" fn second() {
    if runtime().backend.is_active() {
        unsafe { depth_only() };
        if admitted(false) {
            return;
        }
    }
    unsafe { call(SECOND_GATHER) };
}

pub(super) unsafe extern "system" fn temporal() {
    if !runtime().backend.is_active() || !admitted(true) {
        unsafe { call(TEMPORAL) };
    }
}
