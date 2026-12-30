//! Adapted from upstream v0.9.0, GPL-3.0-or-later

use super::*;
use frontdoor::{Gate, key_light_of, light_frame};
use probe_resolve::{Admission, Key};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

struct Backend(AtomicBool);
static OFF: Backend = Backend(AtomicBool::new(false));
static ACTIVE: Backend = Backend(AtomicBool::new(true));

// Any callback beyond the initial switch check is a failure during install.
impl PtBackend for Backend {
    fn is_active(&self) -> bool {
        self.0.load(Relaxed)
    }
    fn work_mode(&self) -> PtWorkMode {
        unreachable!()
    }
    fn current_epoch(&self) -> u64 {
        unreachable!()
    }
    fn reset(&self) {
        unreachable!()
    }
    fn targets(&self, _: [u32; 2], _: TargetIds) {
        unreachable!()
    }
    fn publish_lights(&self, _: &mut Vec<LightRecord>, _: [f32; 3], _: u64, _: usize) {
        unreachable!()
    }
    fn begin(&self, _: u32) {
        unreachable!()
    }
    fn before_masks(&self, _: usize, _: &MaterialFrame) -> bool {
        unreachable!()
    }
    fn after_masks(&self, _: usize, _: &MaterialFrame) {
        unreachable!()
    }
    fn material(&self, _: usize, _: &MaterialFrame) -> bool {
        unreachable!()
    }
    fn lighting_policy(&self, _: u64, _: Option<KeyLight>) -> [bool; 2] {
        unreachable!()
    }
    fn lighting(&self, _: usize, _: &LightingFrame) -> bool {
        unreachable!()
    }
    fn lighting_fallback(&self, _: usize, _: &LightingFrame) -> bool {
        unreachable!()
    }
    fn resolve_probes(&self, _: usize, _: &ProbeFrame) -> bool {
        unreachable!()
    }
    fn clear_histories(
        &self,
        _: usize,
        _: [u32; 2],
        _: Option<[u32; 2]>,
        _: f32,
        _: [usize; 6],
    ) -> bool {
        unreachable!()
    }
    fn cancel_reuse(&self, _: u32) {
        unreachable!()
    }
}

#[test]
fn inactive_never_inspects_the_title_or_backend_and_invalid_images_are_refused() {
    assert_eq!(PtWorkMode::default().lighting, [false; 2]);
    for backend in [&OFF, &ACTIVE] {
        for base in [0, usize::MAX] {
            // No valid mapping required on either short-circuit.
            unsafe { install(base, backend) }.unwrap();
        }
    }
}

#[test]
fn every_byte_of_every_guard_and_edit_is_required() {
    let edits = edits();
    let all: Vec<_> = GUARDS
        .iter()
        .copied()
        .chain(edits.iter().map(|e| (e.at, e.old.as_slice())))
        .collect();
    for (i, &(at, bytes)) in all.iter().enumerate() {
        assert!(!bytes.is_empty() && at + bytes.len() < image::BYTES);
        for j in 0..bytes.len() {
            let mut n = 0;
            let result = mismatch(&edits, |rva, expected| {
                let (original, data) = all[n];
                assert_eq!(original, rva);
                let changed = n == i;
                n += 1;
                if changed {
                    let mut bad = data.to_vec();
                    bad[j] ^= 1;
                    bad == expected
                } else {
                    data == expected
                }
            });
            assert_eq!(result, Some(at), "title+{at:#x}, byte {j}");
        }
    }
    assert_eq!(mismatch(&edits, |_, _| true), None);
    for (i, e) in edits.iter().enumerate() {
        assert!(edits[..i].iter().all(|other| other.at.abs_diff(e.at) >= 5));
        if e.old[0] == 0xb9 {
            assert_eq!(e.at, 0xcd17a0);
            assert_eq!(e.old, [0xb9, 0x46, 0, 0x55, 0]);
            continue;
        }
        assert_ne!(e.hook, 0);
        let dst = (e.at + 5)
            .wrapping_add_signed(i32::from_le_bytes(e.old[1..].try_into().unwrap()) as isize);
        assert!(
            GUARDS.iter().any(|(at, _)| *at == dst),
            "unguarded callee {dst:#x}"
        );
    }
    assert_eq!(
        edits.iter().find(|e| e.at == 0xf7e60).unwrap().old,
        [0xe8, 0xcb, 0x84, 0xe9, 4]
    );
    assert_eq!(
        edits.iter().find(|e| e.at == 0x229e3c).unwrap().old,
        [0xe8, 0xef, 0x64, 0xd6, 4]
    );
    assert!(GUARDS.contains(&(0x16f0430, &[0xe8, 0x5b, 0xcb, 0x77, 3][..])));
    assert!(!edits.iter().any(|e| e.at == 0x16f0430 || e.at == 0x22a3b5));
}

#[test]
#[ignore = "needs the game's program (VCRR_TEST_PROGRAM)"]
fn retail_preflight_rollback_and_install() {
    let laid = super::super::program_tests::lay_out();
    let base = laid.base;
    let edits = edits();
    assert_eq!(laid.info.size_of_image as usize, image::BYTES);
    let pristine = || {
        assert_eq!(
            mismatch(&edits, |rva, bytes| image::matches(base, rva, bytes)),
            None
        )
    };
    pristine();
    // SAFETY: private relocated mapping of the verified image. No title threads.
    unsafe {
        install(base, &OFF).unwrap();
        pristine();
        assert!(INSTALLED.get().is_none());
        for &(rva, code) in GUARDS {
            let byte = (base + rva + code.len() - 1) as *mut u8;
            *byte ^= 1;
            install(base, &ACTIVE).unwrap();
            assert!(INSTALLED.get().is_none(), "unexpected install at {rva:#x}");
            *byte ^= 1;
        }
        for &e in &edits {
            let byte = (base + e.at + 4) as *mut u8;
            *byte ^= 1;
            assert!(!apply_all(base, &edits, |_| panic!("preflight allowed writes")).unwrap());
            *byte ^= 1;
        }
        pristine();
        for failed in &edits {
            let mut reached = false;
            let installed = apply_all(base, &edits, |e| {
                if e.at == failed.at {
                    reached = true;
                    return Err("injected loader refusal".into());
                }
                e.apply(base)
            })
            .unwrap();
            assert!(!installed && reached);
            pristine();
        }
        install(base, &ACTIVE).unwrap();
        assert_eq!(runtime().base, base);
        for e in edits {
            assert!(
                !image::matches(base, e.at, &e.old),
                "unmodified site {:#x}",
                e.at
            );
            assert_eq!(read::<u8>(base + e.at), e.old[0]);
        }
        assert!(image::matches(base, 0xcd17a0, &[0xb9, 0, 0, 0, 0]));
        assert!(
            GUARDS
                .iter()
                .all(|&(at, code)| image::matches(base, at, code))
        );
        check_forwarding(base);
    }
}

// Invoke the installed branches with stand-ins at the original destinations.
// None of the game's own code runs. This checks both rel32 redirects and the
// register/stack ABI of the callbacks when the backend declines work.
unsafe fn check_forwarding(base: usize) {
    use std::sync::atomic::AtomicU32;
    static STOCK: AtomicU32 = AtomicU32::new(0);
    unsafe extern "system" fn pass() {
        STOCK.fetch_add(1, Relaxed);
    }
    unsafe extern "system" fn view() -> usize {
        0x1234_5678
    }
    unsafe extern "system" fn dispatch(ctx: usize, x: u32, y: u32, z: u32) {
        if (ctx, x, y, z) == (123, 17, 29, 3) {
            STOCK.fetch_add(1, Relaxed);
        }
    }
    type Collector =
        unsafe extern "system" fn(usize, usize, usize, f32, u32, usize, u8, u8, f32, u8) -> usize;
    unsafe extern "system" fn collector(
        a: usize,
        b: usize,
        c: usize,
        cull: f32,
        cap: u32,
        d: usize,
        e: u8,
        f: u8,
        angle: f32,
        g: u8,
    ) -> usize {
        if (a, b, c, cull, cap, d, e, f, angle, g) == (1, 2, 3, -3.75, 2048, 6, 7, 8, 5.25, 10) {
            return 0x1234_5678_90ab;
        }
        0
    }
    let branch = |at: usize| {
        // SAFETY: installed, verified rel32 sites in this private mapping.
        let delta = unsafe { read::<i32>(base + at + 1) };
        (base + at + 5).wrapping_add_signed(delta as isize)
    };
    ACTIVE.0.store(false, Relaxed);
    unsafe {
        for (at, hook) in [
            (COLLECTOR, collector as *const () as usize),
            (DISPATCH, dispatch as *const () as usize),
            (INDIRECT_VIEW, view as *const () as usize),
            (SUN_TARGET, view as *const () as usize),
        ]
        .into_iter()
        .chain(
            [
                MASK_PASS,
                FIRST_GATHER,
                SECOND_GATHER,
                TEMPORAL,
                LIGHTING,
                SUN_BIND,
            ]
            .map(|at| (at, pass as *const () as usize)),
        ) {
            let (_, bytes) = GUARDS.iter().find(|(rva, _)| *rva == at).unwrap();
            vcrr_loader::replace(base + at, &bytes[..5], hook).unwrap();
        }
        for at in [0xf7e60, 0x229e3c] {
            let run: Collector = std::mem::transmute(branch(at));
            assert_eq!(
                run(1, 2, 3, -3.75, 2048, 6, 7, 8, 5.25, 10),
                0x1234_5678_90ab
            );
        }
        let masks: unsafe extern "system" fn(usize, u32, u32, u32) =
            std::mem::transmute(branch(0x35d999c));
        masks(123, 17, 29, 3);
        for at in [
            0x15b5826, 0x15b6333, 0x15b6338, 0x15b633d, 0x15b6596, 0x1d9615,
        ] {
            let run: unsafe extern "system" fn() = std::mem::transmute(branch(at));
            run();
        }
        assert_eq!(STOCK.load(Relaxed), 7);
        for at in [0x20667b, 0x35db817, 0x35dbf42] {
            let run: unsafe extern "system" fn() -> usize = std::mem::transmute(branch(at));
            assert_eq!(run(), 0x1234_5678);
        }
    }
}

fn put<T: Copy>(bytes: &mut [u8], at: usize, value: T) {
    assert!(bytes.len() >= at + size_of::<T>());
    unsafe {
        bytes
            .as_mut_ptr()
            .add(at)
            .cast::<T>()
            .write_unaligned(value)
    };
}

#[test]
fn ring_uses_the_selected_buffer_and_masks_stride_flags() {
    let mut buffer = [0u8; 0x40];
    let mut ring = [0usize; 16];
    ring[2] = buffer.as_ptr() as usize;
    let entry = |i| unsafe { scene_hook::ring_entry(ring.as_ptr() as usize, i) };
    assert_eq!(unsafe { scene_hook::ring_entry(0, 0) }, None);
    assert_eq!(entry(0), None);
    assert_eq!(entry(16), None);
    assert_eq!(entry(2), None);
    put(&mut buffer, 8, 10u32);
    put(&mut buffer, 0xc, 0xf074u16);
    assert_eq!(entry(2), None);
    put(&mut buffer, 0x38, 0x7000_1234_0000u64);
    assert_eq!(entry(2), Some((0x7000_1234_0000, 1160, 10)));
    put(&mut buffer, 8, 100_000u32);
    assert_eq!(entry(2), Some((0x7000_1234_0000, 11_600_000, u16::MAX)));
    put(&mut buffer, 0xc, 64u16);
    assert_eq!(entry(2), None);
    put(&mut buffer, 0xc, 116u16);
    put(&mut buffer, 0x38, u64::MAX);
    assert_eq!(entry(2), None);
    put(&mut buffer, 8, 0u32);
    assert_eq!(entry(2), None);
}

#[test]
fn partitions_must_be_the_live_main_pair_in_order() {
    use scene_hook::partition_pair as pair;
    assert_eq!(pair(4, 0, 1, 1), Some([0, 1]));
    assert_eq!(pair(64, 0, 63, 63), Some([0, 63]));
    for (count, first, sel, expected) in [
        (4, 1, 0, 1),
        (4, 0, 0, 0),
        (4, 0, 2, 1),
        (1, 0, 1, 1),
        (65, 0, 1, 1),
        (4, 0, 257, 1),
    ] {
        assert_eq!(pair(count, first, sel, expected), None);
    }
}

#[test]
fn both_tlas_roots_and_handles_follow_the_same_validated_selector() {
    let mut scene = [0u8; 0x400];
    let mut builds = [0u8; 0x70 * 3];
    let mut a = [0u8; 32];
    let mut b = [0u8; 32];
    put(&mut a, 24, 10u64);
    put(&mut b, 24, 20u64);
    let views = [a.as_ptr() as usize, 0, b.as_ptr() as usize];
    for at in [4, 0x14, 0x10c] {
        put(&mut scene, at, 3u32);
    }
    put(&mut scene, 8, views.as_ptr() as usize);
    put(&mut scene, 0x18, builds.as_ptr() as usize);
    put(&mut builds, 0x18, 100u64);
    put(&mut builds, 0xf8, 200u64);
    let at = scene.as_ptr() as usize;
    let resolve = || unsafe { scene_hook::resolve(at, 2, 2, |_, _| true) };
    assert_eq!(resolve(), None);
    put(&mut scene, 0x224, 250f32);
    put(&mut scene, 0x394, 300f32);
    assert_eq!(
        resolve(),
        Some(Scene {
            handles: [10, 20],
            roots: [100, 200],
            near_radius: 300.0
        })
    );
    put(&mut scene, 0x394, f32::NAN);
    assert_eq!(resolve().unwrap().near_radius, 250.0);
    assert_eq!(
        unsafe { scene_hook::resolve(at, 2, 2, |_, i| i == 0) },
        None
    );
    assert_eq!(unsafe { scene_hook::resolve(at, 1, 1, |_, _| true) }, None);
    for field in [4, 0x14] {
        put(&mut scene, field, 2u32);
        assert_eq!(resolve(), None);
        put(&mut scene, field, 3u32);
    }
    put(&mut builds, 0xf8, 0u64);
    assert_eq!(resolve(), None);
}

#[test]
fn key_light_uses_direction_and_linear_radiance_not_sun_vector_length() {
    let dir = [0.0, 0.6, 0.8];
    for scale in [0.01, 1.0, 10000.0] {
        let sun = dir.map(|n| n * scale);
        let key = key_light_of(dir, sun, 10.0, [0.2, 0.3, 0.5]).unwrap();
        assert_eq!(key.radiance, [2., 3., 5.]);
        assert!(key.is_sun);
        assert!(!key_light_of([0., 0., 1.], sun, 1., [1.; 3]).unwrap().is_sun);
    }
    for bad in [[0.; 3], [f32::NAN; 3], [f32::INFINITY; 3]] {
        assert!(key_light_of(bad, dir, 1., dir).is_none());
        assert!(!key_light_of(dir, bad, 1., dir).unwrap().is_sun);
    }
    assert!(key_light_of(dir, dir, f32::NAN, dir).is_none());
}

#[test]
fn first_bind_is_stock_and_a_failed_write_changes_only_the_next_bind() {
    let g = Gate::new();
    assert!(!g.latched(0));
    for (serial, bound, success) in [
        (1, false, true),
        (2, true, true),
        (3, true, false),
        (4, false, true),
        (5, true, true),
    ] {
        assert_eq!(g.latch(serial, 0), bound);
        g.wrote(success.then_some(0));
        assert_eq!(g.latched(serial), bound);
        assert!(!g.latched(serial + 1));
    }
    assert!(
        !g.latch(6, 1),
        "reset must invalidate an otherwise healthy target"
    );
    g.clear();
    assert!(!g.latched(5) && !g.latch(6, 0));
}

#[test]
fn held_lanes_fill_only_bound_targets_and_resolve_once() {
    let gates = [Gate::new(), Gate::new()];
    light_frame::<()>(&gates, 1, 0, [false; 2], || panic!(), |_, _, _| panic!());
    let mut count = 0;
    let mut work = Vec::new();
    light_frame(
        &gates,
        2,
        0,
        [true; 2],
        || {
            count += 1;
            Some(42)
        },
        |scene, i, trace| {
            assert_eq!(scene, 42);
            work.push((i, trace));
            true
        },
    );
    assert_eq!(count, 1);
    assert_eq!(work, [(0, true), (1, true)]);
    assert!(gates[1].latch(3, 0));
    work.clear();
    light_frame(
        &gates,
        3,
        0,
        [false; 2],
        || Some(()),
        |_, i, trace| {
            work.push((i, trace));
            true
        },
    );
    assert_eq!(work, [(1, false)]);
    assert!(gates[1].latched(3));
    assert!(gates.iter().all(|g| !g.latch(4, 0)));
    light_frame::<()>(&gates, 4, 0, [true; 2], || None, |_, _, _| panic!());
    assert!(gates.iter().all(|g| !g.latch(5, 0)));
}

#[test]
fn histories_keep_fixed_slots_and_clear_the_opposite_side() {
    let off = frontdoor::target_ids(false, |rva| rva, [10, 20]);
    let on = frontdoor::target_ids(true, |rva| rva, [10, 20]);
    assert_eq!(off.history, [0; 13]);
    assert_eq!(
        off,
        TargetIds {
            history: [0; 13],
            ..on
        }
    );
    assert_eq!(
        on.history,
        [
            0x876a240, 0x876a248, 0x876a270, 0x876a278, 0x876a290, 0x876a298, 0x876a2b0, 0x876a2b8,
            0x876a310, 0x876a318, 0x876e8f0, 0x876e8f8, 0x876e330
        ]
    );
    let ids: std::collections::HashSet<_> = on
        .guides
        .into_iter()
        .chain(on.wet)
        .chain(on.lit)
        .chain(on.outputs)
        .chain(on.history)
        .collect();
    assert_eq!(ids.len(), 25);
    for p in [0, 1] {
        let pairs = probe_resolve::history_pairs(p, false);
        assert_eq!(pairs, probe_resolve::history_pairs(1 - p, true));
        assert_eq!(
            pairs[0],
            (SIGNED_DEPTH + 8 * (1 - p), SIGNED_DEPTH_UAV + 8 * (1 - p))
        );
        assert_eq!(pairs[4], (DIFFUSE + 8 * (1 - p), DIFFUSE_UAV + 8 * (1 - p)));
        assert_eq!(pairs[5], (HALF + 8 * p, HALF_UAV + 8 * p));
    }
}

#[test]
fn probe_retirement_needs_every_prerequisite() {
    use probe_resolve::eligible;
    let full = PtWorkMode {
        lighting: [true, false],
        real_bounce: true,
        full_estimator: true,
        retire_probes: true,
        reservoirs: true,
        radiance_cache: true,
        live_irradiance_cache: true,
        ..Default::default()
    };
    assert!(eligible(full));
    assert!(!eligible(PtWorkMode::default()));
    for mode in [
        PtWorkMode {
            lighting: [false, true],
            ..full
        },
        PtWorkMode {
            real_bounce: false,
            ..full
        },
        PtWorkMode {
            full_estimator: false,
            ..full
        },
        PtWorkMode {
            retire_probes: false,
            ..full
        },
        PtWorkMode {
            reservoirs: false,
            ..full
        },
        PtWorkMode {
            radiance_cache: false,
            ..full
        },
        PtWorkMode {
            live_irradiance_cache: false,
            ..full
        },
    ] {
        assert!(!eligible(mode));
    }
}

#[test]
fn probe_admission_expires_on_any_mismatch_and_is_consumed_once_in_order() {
    let key = Key {
        ctx: 1,
        serial: 7,
        viewport: 0,
        epoch: 3,
    };
    let mut a = Admission::default();
    let k = Some(key);
    assert!(!a.take(k, false));
    for changed in [
        None,
        Some(Key { ctx: 2, ..key }),
        Some(Key { serial: 8, ..key }),
        Some(Key { epoch: 4, ..key }),
        Some(Key { viewport: 1, ..key }),
    ] {
        a.start(k);
        assert!(!a.take(changed, false));
        assert!(!a.take(k, true));
        a.start(k);
        assert!(a.take(k, false));
        assert!(!a.take(changed, true));
        assert!(!a.take(k, true));
    }
    a.start(k);
    assert!(!a.take(k, true));
    a.start(k);
    assert!(a.take(k, false));
    assert!(a.take(k, true));
    assert!(!a.take(k, true));
}

#[test]
fn texture_and_view_mips_must_agree_with_the_same_nonzero_resource() {
    let mut tex = [0u8; 64];
    let mut t = [0u8; 32];
    let mut v = [0u8; 32];
    put(&mut tex, 0x38, [1920u16, 1080u16]);
    put(&mut t, 8, tex.as_ptr() as usize);
    put(&mut v, 8, tex.as_ptr() as usize);
    let target = t.as_ptr() as usize;
    let view = v.as_ptr() as usize;
    let matches = |size| unsafe { probe_resolve::matches_surface(target, view, size) };
    assert!(!matches([1920, 1080]));
    put(&mut tex, 0x20, 42usize);
    assert!(matches([1920, 1080]));
    put(&mut v, 0x12, 1u8);
    assert!(!matches([1920, 1080]));
    put(&mut t, 0x12, 2u8);
    assert!(matches([960, 540]));
    put(&mut v, 0x16, 0xffffu16);
    assert!(!matches([960, 540]));
    put(&mut v, 8, 0usize);
    assert!(!matches([960, 540]));
}

#[test]
fn exposure_requires_its_own_view_and_nonempty_buffer() {
    let mut buffer = [0u8; 64];
    let mut view = [0u8; 32];
    let b = buffer.as_ptr() as usize;
    let v = view.as_ptr() as usize;
    put(&mut buffer, 8, 3u32);
    put(&mut buffer, 12, 0xf00cu16);
    put(&mut buffer, 0x28, v);
    put(&mut view, 0x18, 42u64);
    assert_eq!(unsafe { frontdoor::exposure(b) }, None);
    put(&mut view, 8, b);
    assert_eq!(
        unsafe { frontdoor::exposure(b) },
        Some((
            v,
            LiveExposure {
                view_handle: 42,
                bytes: 36
            }
        ))
    );
    put(&mut buffer, 12, 0xf000u16);
    assert_eq!(unsafe { frontdoor::exposure(b) }, None);
}

fn spot() -> lights::ExpandedLight {
    let mut out = lights::ExpandedLight([0; 0x100]);
    put(&mut out.0, 0, [102f32, 203., 15.]);
    put(&mut out.0, 0x10, [0.8f32, 0.4, 0.2]);
    put(&mut out.0, 0x20, [0f32, 0., -1.]);
    put(&mut out.0, 0x30, [1f32, 0., 0.]);
    put(&mut out.0, 0x40, [12f32, 7.5]);
    put(&mut out.0, 0x50, [0.9f32, 0.5]);
    put(&mut out.0, 0x84, 2u32);
    out
}

#[test]
fn wide_lights_keep_the_clip_plane_weather_radius_falloff_and_stable_id() {
    let mut light = spot();
    let clip = [0., 0., 1., 4.];
    let id = lights::stable_light_id(10, 20, 30);
    assert_ne!(id, 0);
    assert_ne!(id, lights::stable_light_id(10, 20, 31));
    let pack = |l: &lights::ExpandedLight| lights::pack(l, 3.25, clip, [100., 200., 10.], 2, id);
    let record = pack(&light).unwrap();
    assert_eq!(record.pos_radius, [2., 3., 5., 3.25]);
    assert_eq!(record.dir_cos_outer, [0., 0., -1., 0.5]);
    assert_eq!(record.rgb_intensity, [0.8, 0.4, 0.2, 7.5]);
    assert_eq!(record.clip_plane, clip);
    assert!((record.basis_inv_width[3] - 2.5).abs() < 1e-5);
    assert_eq!(record.meta, [2, 2, id, 255]);
    for at in [0, 0x10, 0x20, 0x30, 0x44, 0x50, 0x54] {
        let mut bad = spot();
        put(&mut bad.0, at, f32::NAN);
        assert!(pack(&bad).is_none());
    }
    put(&mut light.0, 0x84, 4u32);
    assert!(pack(&light).is_none());
    let far = [0., 100., 0.];
    assert!(!lights::passes_angular_cull(2, 0.5, 0., far, 5.));
    assert!(lights::passes_angular_cull(2, 0.5, 0., far, 0.));
    assert!(lights::passes_angular_cull(4, 2., 20., far, 5.));
}

#[test]
fn collection_exceeds_the_stock_ring_filters_descriptors_and_clears_stale_frames() {
    use lights::ExpandedLight;
    unsafe extern "system" fn expand(
        _: usize,
        _: usize,
        idx: u32,
        flag: u8,
        out: *mut ExpandedLight,
        weight: f32,
        enabled: u8,
    ) -> f32 {
        if idx != 1 || flag != 1 || weight != 1.0 || enabled != 1 || out as usize % 16 != 0 {
            return 0.;
        }
        unsafe {
            out.write(spot());
        }
        1.
    }
    unsafe extern "system" fn radius(_: *const ExpandedLight) -> f32 {
        3.25
    }
    unsafe extern "system" fn clip_index(word: u32) -> u32 {
        word & 0xffff
    }
    unsafe extern "system" fn clip_pack(
        out: *mut [f32; 4],
        plane: *const [f32; 4],
        w: f32,
        scale: f32,
    ) {
        let mut value = unsafe { plane.read() };
        value[3] = w + scale;
        unsafe { out.write(value) };
    }
    let helpers = lights::Helpers {
        expand,
        radius,
        clip_index,
        clip_pack,
    };
    let mut owner0 = [0u8; 0x90];
    let mut owner1 = [0u8; 0x98];
    let planes = [[0f32; 4], [0., 0., 1., 8.]];
    let scales = [0f32, 2.];
    let owner2 = [planes.as_ptr() as usize, 0, scales.as_ptr() as usize];
    let indices = [0u32, 0x10001];
    let kinds = [4u8, 2];
    put(&mut owner0, 0x80, indices.as_ptr() as usize);
    put(&mut owner0, 0x88, 2u16);
    put(&mut owner1, 0x90, kinds.as_ptr() as usize);
    let mut desc = [0u8; 32];
    put(&mut desc, 0, owner0.as_ptr() as usize);
    put(&mut desc, 8, owner1.as_ptr() as usize);
    put(&mut desc, 16, owner2.as_ptr() as usize);
    put(&mut desc, 28, 1u16);
    desc[30] = 255;
    desc[31] = 3;
    let mut sources = vec![desc; 4099];
    sources[0][31] = 0;
    sources[1][28] = 0;
    put(&mut sources[2], 0, 0usize);
    let mut out = Vec::new();
    let collect = |n, angle, out: &mut Vec<_>| unsafe {
        lights::collect(
            &helpers,
            sources.as_ptr() as usize,
            n,
            [100., 200., 10.],
            angle,
            out,
        );
    };
    collect(sources.len(), 5., &mut out);
    assert_eq!(out.len(), 4096);
    assert_eq!(out[0].pos_radius, [2., 3., 5., 3.25]);
    assert_eq!(out[0].clip_plane, [0., 0., 1., 10.]);
    assert_eq!(out.first(), out.last());
    collect(sources.len(), 89., &mut out);
    assert!(out.is_empty());
    collect(4, 0., &mut out);
    assert_eq!(out.len(), 1);
    collect(0, 0., &mut out);
    assert!(out.is_empty());
}

#[test]
fn changed_image_never_writes_and_late_refusal_restores_earlier_calls_without_a_game_file() {
    // Only the touched pages are populated. No title or trampoline is executed.
    let sites = edits();
    let mut mock = vec![
        0u8;
        GUARDS
            .iter()
            .map(|(rva, code)| rva + code.len())
            .chain(sites.iter().map(|e| e.at + 5))
            .max()
            .unwrap()
    ];
    let base = mock.as_mut_ptr() as usize;
    assert!(!unsafe { apply_all(base, &sites, |_| panic!("non-retail write")) }.unwrap());
    for &(at, bytes) in GUARDS {
        mock[at..at + bytes.len()].copy_from_slice(bytes);
    }
    for e in &sites {
        mock[e.at..e.at + 5].copy_from_slice(&e.old);
    }
    let last = sites.last().unwrap();
    mock[last.at + 4] ^= 1;
    assert!(!unsafe { apply_all(base, &sites, |_| panic!("partial install")) }.unwrap());
    mock[last.at + 4] ^= 1;
    let mut writes = 0;
    // SAFETY: the only touched bytes belong to this private, writable array.
    let installed = unsafe {
        apply_all(base, &sites, |e| {
            if e.at == last.at {
                return Err("late refusal".into());
            }
            (base.wrapping_add(e.at) as *mut u8).write(0xcc);
            writes += 1;
            Ok(())
        })
    }
    .unwrap();
    assert!(!installed);
    assert_eq!(writes, sites.len() - 1);
    assert_eq!(
        mismatch(&sites, |at, expected| mock[at..at + expected.len()]
            == *expected),
        None
    );
}

#[test]
fn retained_hit_scene_requires_the_current_epoch_roots_and_complete_span() {
    let good = PinnedHitScene {
        generation: 1,
        reset_epoch: 9,
        tlas_roots: [10, 20],
        hit_records_title_va: 0x70_0000,
        hit_records_bytes: 1160,
        hit_record_count: 10,
        ring_index: 2,
        material_table_title_va: 0x80_0000,
    };
    assert!(good.valid_for([10, 20], 9));
    assert!(!good.valid_for([20, 10], 9));
    assert!(!good.valid_for([10, 20], 10));
    for bad in [
        PinnedHitScene {
            hit_records_bytes: 1159,
            ..good
        },
        PinnedHitScene {
            hit_record_count: 0,
            ..good
        },
        PinnedHitScene {
            ring_index: 16,
            ..good
        },
        PinnedHitScene {
            material_table_title_va: 0,
            ..good
        },
        PinnedHitScene {
            hit_records_title_va: u64::MAX - 1,
            ..good
        },
    ] {
        assert!(!bad.valid_for(good.tlas_roots, 9));
    }
}
