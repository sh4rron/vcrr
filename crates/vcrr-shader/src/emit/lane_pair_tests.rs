//! Lane pairs for a group of one console wave whose split into two 32-lane host waves cannot
//! run as the console does: synthetic wave64 compute programs translated for a simulated host
//! of 32-lane waves (and of 64), without dispatching any of them.
//!
//! Ported from VODKA v0.7.1 (skuza-oss/vodka 0585b40, `buffer_tests.rs`), whose loop cases are
//! adapted from LarpCity #6131 (lysergia25, christopear).

use super::{HostShader, lane_pairs, lower, paired_or_refused, validator::Validator};
use crate::dxbc::Container;
use crate::native::{ComputeIo, HwStage, NativeProgram, ResourceType, RootParam, RootType, StageIo, UsedResource};
use crate::{ShaderError, io, ir, resource, structure};

const EMPTY: Container<'static> = Container { digest: [0; 16], version: (0, 0), size: 0, parts: Vec::new(), raw: &[] };

/// Runs `f` with [`super::host_uses_wave32`] as on a host whose widest wave is 32 lanes
/// (`wave32`) or 64, restoring the setting before even when `f` unwinds.
fn on_host<R>(wave32: bool, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<bool>);
    impl Drop for Restore {
        fn drop(&mut self) {
            lower::TEST_HOST_WAVE32.set(self.0);
        }
    }
    let _restore = Restore(lower::TEST_HOST_WAVE32.replace(Some(wave32)));
    f()
}

/// One console wave of 64 threads. Loads the output UAV from the table in s4, passes s0..s3 to
/// the body in v1..v4, and stores the result in v0 at byte zero.
fn compute(body: &[u32], lds_bytes: u32) -> NativeProgram {
    let mut words = vec![
        0xBE85_0380, // s_mov_b32 s5, 0
        0xF408_0202, // s_load_dwordx4 s[8:11], s[4:5], 0
        125 << 25,
    ];
    for i in 0..4 {
        words.push(0x7E00_0200 | (i + 1) << 17 | i); // v_mov_b32 v(i+1), s(i)
    }
    words.extend_from_slice(body);
    words.extend([
        0xE070_0000, // buffer_store_dword v0, off, s[8:11], 0
        0x8002_0000,
        0xBF81_0000, // s_endpgm
    ]);
    NativeProgram {
        stage: HwStage::Cs,
        wave64: true,
        vgprs: 16,
        layout: vec![
            RootParam {
                root: RootType::Constants,
                table_offset_dwords: 0,
                sgprs: 4,
                base_register: 0,
                user_data: 0,
                slot: 0,
            },
            RootParam {
                root: RootType::Table,
                table_offset_dwords: 0,
                sgprs: 1,
                base_register: 0,
                user_data: 4,
                slot: 1,
            },
        ],
        used: vec![UsedResource {
            kind: ResourceType::Uav,
            root: RootType::Table,
            table_offset_dwords: 0,
            lower_bound: 0,
            stride: 0,
            dwords: 4,
            user_data: 4,
            slot: 1,
        }],
        io: StageIo::Cs(ComputeIo { rsrc2: 5 << 1 | lds_bytes.div_ceil(512) << 15, threads: [64, 1, 1] }),
        code: words.iter().flat_map(|w| w.to_le_bytes()).collect(),
    }
}

/// Validates `shader` where a validator loads; one named by `VCRR_DXIL` must.
fn validate(shader: &HostShader) {
    match Validator::load(Validator::default_path().as_deref()) {
        Ok(mut v) => v.validate(&mut shader.dxil.clone()).expect("DXIL validation"),
        Err(e) => assert!(std::env::var_os("VCRR_DXIL").is_none(), "VCRR_DXIL is set but its validator does not load: {e}"),
    }
}

fn paired(native: &NativeProgram, p: &ir::Program) -> HostShader {
    let (shader, wave) = lane_pairs(&EMPTY, native, p).expect("lane pairs");
    assert_eq!(wave, Some(32));
    assert_eq!(shader.lds_meetings, [0, 0], "the paired form meets at no barrier of its own");
    shader
}

/// The program's stages before lowering.
fn stages(native: &NativeProgram) -> (ir::Program, structure::Structured, resource::Resources, io::Io) {
    let p = ir::build(&native.code, native.wave64, native.vgprs).expect("IR");
    let st = structure::structure(&p).expect("structure");
    let res = resource::track(&p, &native.layout, native.stage, Some(&st)).expect("resources");
    let io = io::raise(&p, native).expect("IO");
    (p, st, res, io)
}

/// The program lowered once as it is, on the host [`on_host`] sets.
fn lowered(
    native: &NativeProgram,
    p: &ir::Program,
    st: &structure::Structured,
    res: &resource::Resources,
    io: &io::Io,
) -> lower::Lowered {
    lower::lower(&lower::Parts {
        native,
        p,
        st,
        io,
        res,
        inputs: Vec::new(),
        outputs: Vec::new(),
        prims: Vec::new(),
        mesh_stride: 0,
    })
    .expect("lowering")
}

/// The hazards of the split lowering on a 32-lane host, then what `emit` makes of the program:
/// lane pairs exactly where the split form has a hazard (`loop_barrier`, `atomics`), else the
/// split form unchanged. On a 64-lane host nothing is flagged and `emit` gives the one wave as
/// it lowers.
fn check_selection(body: &[u32], lds_bytes: u32, loop_barrier: bool, atomics: bool) -> HostShader {
    let native = compute(body, lds_bytes);
    let (p, st, res, io) = stages(&native);
    let emitted = on_host(true, || {
        let split = lowered(&native, &p, &st, &res, &io);
        assert_eq!(split.loop_barriers, loop_barrier);
        assert_eq!(split.split_lds_atomics, atomics);
        assert_eq!(split.wave_size, Some(32));
        if lds_bytes != 0 {
            assert!(split.lds_meetings[0] > 0, "{:?}", split.lds_meetings);
        }
        let emitted = super::emit(&EMPTY, &native, &p, &st, &io, &res).expect("emit");
        if loop_barrier || atomics {
            assert_ne!(emitted.dxil, split.dxil);
            assert_eq!(emitted, paired(&native, &p));
        } else {
            assert_eq!(emitted.dxil, split.dxil);
            assert_eq!(emitted.lds_meetings, split.lds_meetings);
        }
        validate(&emitted);
        emitted
    });
    // wave64 (AMD): no hazard is flagged, and the translation is the one lowering's
    on_host(false, || {
        let wave64 = lowered(&native, &p, &st, &res, &io);
        assert!(!wave64.loop_barriers && !wave64.split_lds_atomics);
        assert_eq!(wave64.wave_size, Some(64));
        let emitted = super::emit(&EMPTY, &native, &p, &st, &io, &res).expect("emit on a 64-lane host");
        assert_eq!(emitted.dxil, wave64.dxil);
    });
    emitted
}

/// Saves EXEC and jumps past the head on the first round. On later rounds s[12:13] leaves out
/// the lanes that have already left.
const HEAD: [u32; 4] = [
    0xBE8E_047E, // s_mov_b64 s[14:15], exec
    0xBE8C_047E, // s_mov_b64 s[12:13], exec
    0xBF82_0001, // s_branch past the head
    0x87FE_0C00, // s_and_b64 exec, s[0:1], s[12:13]
];

/// A slot ring: each lane leaves when its read is smaller than what its atomic add returns.
#[test]
fn group_memory_in_a_loop_each_lane_leaves_on_its_own_takes_lane_pairs() {
    let mut body = vec![0x7E0A_0280]; // v_mov_b32 v5, 0
    body.extend(HEAD);
    body.extend([
        0xD8D8_0014,
        0x0600_0005, // ds_read_b32 v6, v5 offset:20
        0xD880_0040,
        0x0700_0005,                             // ds_add_rtn_u32 v7, v5, v0 offset:64
        0xBF8C_C07F,                             // s_waitcnt lgkmcnt(0)
        0x7C00_0000 | 0xC1 << 17 | 7 << 9 | 262, // v_cmp_lt_u32 vcc, v6, v7
        0xBE80_246A,                             // s_and_saveexec_b64 s[0:1], vcc
        0x8A8C_7E0C,                             // s_andn2_b64 s[12:13], s[12:13], exec
        0xBF85_FFF6,                             // s_cbranch_scc1 head
        0xBEFE_040E,                             // s_mov_b64 exec, s[14:15]
    ]);
    check_selection(&body, 68, true, false);
}

const LANE_NUMBER: [u32; 4] = [
    0xD765_0005,
    126 | 128 << 9, // v_mbcnt_lo_u32_b32 v5, exec_lo, 0
    0xD766_0005,
    127 | 261 << 9, // v_mbcnt_hi_u32_b32 v5, exec_hi, v5
];

#[test]
fn straight_line_group_memory_keeps_two_host_waves() {
    let mut body = LANE_NUMBER.to_vec();
    body.extend([
        0x340C_0A82, // v_lshlrev_b32 v6, 2, v5
        0xD834_0000,
        0x0000_0506, // ds_write_b32 v6, v5
        0xD8D8_0000,
        0x0900_0006, // ds_read_b32 v9, v6
        0xBF8C_C07F, // s_waitcnt lgkmcnt(0)
    ]);
    check_selection(&body, 256, false, false);
}

/// The lowest lane left leaves each round: the two halves go around 32 and 64 times.
#[test]
fn lane_count_in_a_loop_each_lane_leaves_on_its_own_takes_lane_pairs() {
    let mut body = HEAD.to_vec();
    body.extend([
        0xD765_0008,
        126 | 128 << 9, // v_mbcnt_lo_u32_b32 v8, exec_lo, 0
        0xD766_0008,
        127 | 264 << 9,                          // v_mbcnt_hi_u32_b32 v8, exec_hi, v8
        0x7C00_0000 | 0xC2 << 17 | 8 << 9 | 128, // v_cmp_eq_u32 vcc, 0, v8
        0xBE80_246A,                             // s_and_saveexec_b64 s[0:1], vcc
        0x8A8C_7E0C,                             // s_andn2_b64 s[12:13], s[12:13], exec
        0xBF85_FFF7,                             // s_cbranch_scc1 head
        0xBEFE_040E,                             // s_mov_b64 exec, s[14:15]
    ]);
    check_selection(&body, 0, true, false);
}

/// Two returning LDS counter atomics in straight-line code, on separate dwords (as
/// CS_Visibility, 369cbe906ea72764, takes emitter sort-key prefixes and sorted-buffer base
/// offsets): the two host waves would race at each on their own, so the one console wave pairs.
#[test]
fn several_returning_lds_counter_atomics_take_lane_pairs() {
    let body = [
        0x7E0A_0280, // v_mov_b32 v5, 0
        0x4A0C_0181, // v_add_nc_u32 v6, 1, v0
        0xD880_0008,
        0x0700_0005, // ds_add_rtn_u32 v7, v5, v0 offset:8
        0xD880_000C,
        0x0800_0605, // ds_add_rtn_u32 v8, v5, v6 offset:12
        0xBF8C_C07F, // s_waitcnt lgkmcnt(0)
        0x4A00_1107, // v_add_nc_u32 v0, v7, v8
    ];
    check_selection(&body, 64, false, true);
}

#[test]
fn one_returning_lds_counter_atomic_keeps_two_host_waves() {
    let body = [
        0x7E0A_0280, // v_mov_b32 v5, 0
        0xD880_0008,
        0x0700_0005, // ds_add_rtn_u32 v7, v5, v0 offset:8
        0xBF8C_C07F, // s_waitcnt lgkmcnt(0)
        0x7E00_0307, // v_mov_b32 v0, v7
    ];
    check_selection(&body, 64, false, false);
}

/// What `emit_forms` gives for a form with a hazard: lane pairs in waves of 32 when they are
/// made; else on a 32-lane host a refusal that names the program, the hazard and why the pairs
/// were refused (a descriptor read only as data refused as such, for the measured retry); on a
/// 64-lane host the form as it is. Without a hazard the form stands everywhere.
#[test]
fn a_refused_pairing_refuses_on_wave32_and_keeps_the_form_on_wave64() {
    let shader = |byte| HostShader {
        stage: HwStage::Cs,
        dxil: vec![byte],
        user_data: Vec::new(),
        samplers: Vec::new(),
        static_samplers: Vec::new(),
        root_cbvs: Vec::new(),
        root_srvs: Vec::new(),
        root_uavs: Vec::new(),
        root_indexed_views: Vec::new(),
        half_views: Vec::new(),
        half_accesses: 0,
        lds_meetings: [0; 2],
        constant_reads: Vec::new(),
        slot_views: Vec::new(),
    };
    let (split, pairs) = (shader(1), shader(2));
    let hash = 0x0123_4567_89ab_cdef;
    let hazard = "a group barrier in a loop each lane leaves on its own";
    for host32 in [true, false] {
        let choose = |attempt| paired_or_refused(split.clone(), attempt, hash, host32, hazard);
        assert_eq!(choose(None), Ok(split.clone()));
        assert_eq!(choose(Some(Ok((pairs.clone(), Some(32))))), Ok(pairs.clone()));
        let data = || ShaderError::Unsupported { offset: 0x2F, what: lower::ONLY_DATA };
        assert_eq!(choose(Some(Err(data()))), if host32 { Err(data()) } else { Ok(split.clone()) });
        let refusal = |what| (Err(ShaderError::Unsupported { offset: 0, what }), what);
        for (attempted, reason) in [
            refusal("lane pairs: a write to memory other than the thread group's"),
            refusal("lane pairs: a per-lane branch that reads and writes group memory"),
            (Ok((pairs.clone(), Some(64))), "64-lane waves"),
        ] {
            let result = choose(Some(attempted));
            if !host32 {
                assert_eq!(result, Ok(split.clone()));
                continue;
            }
            let Err(ShaderError::Unsupported { what, .. }) = result else {
                panic!("expected a refusal on a 32-lane host for {reason}");
            };
            for detail in ["0123456789abcdef", "loop", "32-lane", reason] {
                assert!(what.contains(detail), "{detail:?} missing from {what:?}");
            }
        }
    }
}
