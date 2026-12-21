//! Optional distant heat-haze strip (`VCRR_HEAT_HAZE`, on by default; set to
//! `0` or `off` to strip heat-haze distortion while keeping sky/atmosphere
//! scattering and the rest of early composite intact).
//!
//! Leaving `VCRR_HEAT_HAZE` unset or on keeps [`heat_haze_strip_applies`]
//! returning `false` for every container so existing shader caches stay 100%
//! valid with zero shader rebuilds. Turning it off only changes the cache key
//! (and retranslates) the small handful of `*HeatHaze*` shaders that match.

use crate::dxbc::{Container, FourCC};
use crate::gfx10::{self, Fields, Operand};
use crate::native::{HwStage, NativeProgram};

#[cfg(test)]
thread_local! {
    static FORCED: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` with the heat-haze strip forced on (`true`) or off (`false`) in tests.
#[cfg(test)]
pub(crate) fn with_strip<R>(strip: bool, f: impl FnOnce() -> R) -> R {
    crate::with_translation_setting(&FORCED, Some(strip), f)
}

fn parse_strip_env(raw: Option<&str>) -> bool {
    let Some(val) = raw else {
        return false;
    };
    matches!(
        val.trim().to_ascii_lowercase().as_str(),
        "0" | "off" | "false" | "no"
    )
}

/// Whether `VCRR_HEAT_HAZE` asks to strip distant heat-haze distortion
/// (default `false`: heat haze stays enabled).
pub fn heat_haze_strip_enabled() -> bool {
    #[cfg(test)]
    if let Some(strip) = FORCED.get() {
        return strip;
    }
    static STRIP: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *STRIP.get_or_init(|| parse_strip_env(std::env::var("VCRR_HEAT_HAZE").ok().as_deref()))
}

/// `PS_EarlyComposite_HeatHaze_*` (`Simple`, `Double`, and `Downsample`
/// variants): these pixel shaders read heat-haze intensity constants at CB
/// offset `0x118`, preload the undistorted `(uv.x, uv.y)` into the export
/// VGPRs, and guard the 8-sample spherical-noise UV distortion block with
/// `s_cbranch_vccnz +rel16`. Rewriting that branch to an unconditional
/// `s_branch +rel16` takes the shader's built-in no-haze fast path, exporting
/// clean undistorted UVs while preserving the rest of early composite.
fn early_composite_heat_haze_branch(native: &NativeProgram) -> Option<(usize, u32)> {
    if native.stage != HwStage::Ps {
        return None;
    }
    let insns = gfx10::decode(&native.code).ok()?;
    insns.windows(11).find_map(|w| {
        let [load, wait, or, cmp, csel, mov_f, vcmp, mov_y, mov_x, andn2, branch] = w else {
            return None;
        };
        if load.name() != Some("s_buffer_load_dwordx2")
            || wait.name() != Some("s_waitcnt")
            || or.name() != Some("s_or_b32")
            || cmp.name() != Some("s_cmp_lg_u32")
            || csel.name() != Some("s_cselect_b32")
            || mov_f.name() != Some("v_mov_b32")
            || vcmp.name() != Some("v_cmp_eq_u32")
            || mov_y.name() != Some("v_mov_b32")
            || mov_x.name() != Some("v_mov_b32")
            || andn2.name() != Some("s_andn2_b64")
            || branch.name() != Some("s_cbranch_vccnz")
        {
            return None;
        }
        let Fields::Smem {
            data: Some(Operand::Scalar { dwords: 2, .. }),
            offset: 0x118,
            ..
        } = load.fields(native.wave64)
        else {
            return None;
        };
        let &[word] = branch.words.as_slice() else {
            return None;
        };
        let rel = word & 0xffff;
        if word >> 16 != 0xbf87 || rel == 0 || rel >= 0x8000 {
            return None;
        }
        Some((branch.offset, 0xbf82_0000 | rel))
    })
}

/// `CS_ApplyDiffusionInScattering_HeatHaze` and
/// `CS_IndirectApplyDiffusionInScattering_HeatHaze`: both compute shaders split
/// lanes into a no-heat-haze `if` branch (`v_mov_b32 v<h>, 0; s_waitcnt
/// vmcnt(0)`) and a heat-haze `else` branch (`s_andn2_b64 exec, s[save], exec;
/// s_cbranch_execz +rel`) containing the 6-sample spherical-noise distortion
/// guarded by the `1e-5` (`0x3727c5ac`) amplitude threshold, followed by the
/// atmospheric sky/in-scattering pass. Routing every active lane through the
/// `if` branch zeros the haze factor, skips heat-haze distortion & motion
/// perturbation, preserves `vcc`, and leaves sky/atmosphere scattering intact.
fn scattering_heat_haze_guard(native: &NativeProgram) -> Option<(usize, u32)> {
    const THRESHOLD: u32 = 0x3727_c5ac; // 1e-5f heat-haze amplitude threshold
    const NOP: u32 = 0xbf80_0000;
    if native.stage != HwStage::Cs {
        return None;
    }
    let insns = gfx10::decode(&native.code).ok()?;
    let has_threshold = insns.iter().any(|i| {
        i.name() == Some("v_cmpx_lt_f32") && matches!(i.words.as_slice(), [_, THRESHOLD])
    });
    if !has_threshold {
        return None;
    }
    insns.windows(6).find_map(|w| {
        let [guard, skip_if, zero, wait, flip, skip_else] = w else {
            return None;
        };
        if skip_if.name() != Some("s_cbranch_execz")
            || skip_if.words.first().copied() != Some(0xbf88_0002)
            || zero.name() != Some("v_mov_b32")
            || !matches!(zero.words.as_slice(), &[z] if z & 0xfe01_ffff == 0x7e00_0280)
            || wait.name() != Some("s_waitcnt")
            || flip.name() != Some("s_andn2_b64")
            || skip_else.name() != Some("s_cbranch_execz")
        {
            return None;
        }
        let &[else_w] = skip_else.words.as_slice() else {
            return None;
        };
        let rel = else_w & 0xffff;
        if else_w >> 16 != 0xbf88 || rel < 0x100 || rel >= 0x8000 {
            return None;
        }
        let &[gw] = guard.words.as_slice() else {
            return None;
        };
        if guard.name() == Some("s_and_saveexec_b64") && gw & 0xff80_ffff == 0xbe80_246a {
            let sdst = (gw >> 16) & 0x7f;
            // s_mov_b64 s[sdst:sdst+1], exec (preserves vcc, keeps all active lanes in `if`)
            return Some((guard.offset, 0xbe80_047e | (sdst << 16)));
        }
        if guard.name() == Some("v_cmpx_eq_u32") && gw & 0xfffe_00ff == 0x7da4_0080 {
            // exec already matches the saved mask from the prior s_mov_b64 s[save], exec
            return Some((guard.offset, NOP));
        }
        None
    })
}

fn heat_haze_patch(native: &NativeProgram) -> Option<(usize, u32)> {
    early_composite_heat_haze_branch(native).or_else(|| scattering_heat_haze_guard(native))
}

fn ruled(native: &NativeProgram) -> bool {
    super::by_hash::code_rules(&native.code).next().is_some()
}

/// Whether [`apply`] patches `native`: the strip asked for and a heat-haze
/// branch found (what keys `emit/heat_haze.rs` into the program's translation).
pub(super) fn strips(native: &NativeProgram) -> bool {
    heat_haze_strip_enabled() && !ruled(native) && heat_haze_patch(native).is_some()
}

/// Applies the heat-haze strip patch to `native` when `VCRR_HEAT_HAZE=0`.
pub(super) fn apply(native: &mut NativeProgram) -> bool {
    if !heat_haze_strip_enabled() || ruled(native) {
        return false;
    }
    if let Some((at, word)) = heat_haze_patch(native) {
        native.code[at..at + 4].copy_from_slice(&word.to_le_bytes());
        return true;
    }
    false
}

/// Whether `VCRR_HEAT_HAZE=0` modifies a program in `container` (used by the
/// shader cache so enabling/disabling heat haze only retranslates affected
/// `*HeatHaze*` shaders and causes zero rebuilds when heat haze is on).
pub fn heat_haze_strip_applies(container: &[u8]) -> bool {
    if !heat_haze_strip_enabled() {
        return false;
    }
    if container.len() > 16_384 || !container.windows(8).any(|w| w == b"HeatHaze") {
        return false;
    }
    let Ok(c) = Container::parse(container) else {
        return false;
    };
    let Some(dxil) = c.part(FourCC::DXIL) else {
        return false;
    };
    let Ok(programs) = crate::native_programs(dxil.data) else {
        return false;
    };
    programs
        .iter()
        .filter(|p| !ruled(p))
        .any(|p| heat_haze_patch(p).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::{ComputeIo, StageIo};

    const ENDPGM: u32 = 0xbf81_0000;
    const NOP: u32 = 0xbf80_0000;
    const WAIT: u32 = 0xbf8c_0000;

    fn program(stage: HwStage, words: &[u32]) -> NativeProgram {
        let io = match stage {
            HwStage::Cs => StageIo::Cs(ComputeIo {
                rsrc2: 0,
                threads: [8, 8, 1],
            }),
            _ => StageIo::Ps {
                inputs: Vec::new(),
                input_addr: 0,
                db_shader_control: 0,
                cb_shader_mask: 0,
                patches: Vec::new(),
            },
        };
        NativeProgram {
            stage,
            wave64: true,
            vgprs: 16,
            layout: Vec::new(),
            used: Vec::new(),
            io,
            code: words.iter().flat_map(|w| w.to_le_bytes()).collect(),
        }
    }

    fn padded_program(stage: HwStage, head: &[u32], skip: usize) -> NativeProgram {
        let mut words = head.to_vec();
        words.resize(words.len() + skip, NOP);
        words.push(ENDPGM);
        program(stage, &words)
    }

    fn early_composite_sample() -> NativeProgram {
        padded_program(
            HwStage::Ps,
            &[
                0xf424_0016,
                0xfa00_0118, // s_buffer_load_dwordx2 s[0:1], s[44:47], 0x118
                WAIT,
                0x8800_0100, // s_or_b32 s0, s0, s1
                0xbf07_8000, // s_cmp_lg_u32 s0, 0
                0x8500_80c1, // s_cselect_b32 s0, -1, 0
                0x7e0a_0200, // v_mov_b32 v5, s0
                0x7d84_0ac1, // v_cmp_eq_u32 vcc, -1, v5
                0x7e0a_0302, // v_mov_b32 v5, v2
                0x7e0e_0300, // v_mov_b32 v7, v0
                0x8aea_6a7e, // s_andn2_b64 vcc, exec, vcc
                0xbf87_012a, // s_cbranch_vccnz +0x12a
            ],
            0x12a,
        )
    }

    fn scattering_sample(cmpx_guard: bool) -> NativeProgram {
        if cmpx_guard {
            padded_program(
                HwStage::Cs,
                &[
                    0x7da4_1080, // v_cmpx_eq_u32 exec, 0, v8
                    0xbf88_0002, // s_cbranch_execz +2
                    0x7e14_0280, // v_mov_b32 v10, 0
                    0xbf8c_3f70, // s_waitcnt vmcnt(0)
                    0x8afe_7e4a, // s_andn2_b64 exec, s[74:75], exec
                    0xbf88_015d, // s_cbranch_execz +0x15d
                    0x7c22_26ff,
                    0x3727_c5ac, // v_cmpx_lt_f32 exec, 1e-5, v19
                ],
                0x15d,
            )
        } else {
            padded_program(
                HwStage::Cs,
                &[
                    0xbeca_246a, // s_and_saveexec_b64 s[74:75], vcc
                    0xbf88_0002, // s_cbranch_execz +2
                    0x7e12_0280, // v_mov_b32 v9, 0
                    0xbf8c_3f70, // s_waitcnt vmcnt(0)
                    0x8afe_7e4a, // s_andn2_b64 exec, s[74:75], exec
                    0xbf88_015e, // s_cbranch_execz +0x15e
                    0x7c22_24ff,
                    0x3727_c5ac, // v_cmpx_lt_f32 exec, 1e-5, v18
                ],
                0x15e,
            )
        }
    }

    #[test]
    fn env_parsing_defaults_to_heat_haze_on() {
        assert!(!parse_strip_env(None));
        assert!(!parse_strip_env(Some("")));
        assert!(!parse_strip_env(Some("1")));
        assert!(!parse_strip_env(Some("on")));
        assert!(!parse_strip_env(Some("true")));
        assert!(parse_strip_env(Some("0")));
        assert!(parse_strip_env(Some("off")));
        assert!(parse_strip_env(Some("FALSE")));
        assert!(parse_strip_env(Some("no")));
    }

    #[test]
    fn early_composite_branch_is_rewritten_only_when_strip_enabled() {
        let mut p = early_composite_sample();
        let original = p.code.clone();
        assert!(!with_strip(false, || apply(&mut p)));
        assert_eq!(p.code, original);

        assert!(with_strip(true, || apply(&mut p)));
        let insns = gfx10::decode(&p.code).unwrap();
        let patched = insns.iter().find(|i| i.offset == 44).unwrap();
        assert_eq!(patched.name(), Some("s_branch"));
        assert_eq!(patched.words, [0xbf82_012a]);
    }

    #[test]
    fn scattering_guards_are_rewritten_for_both_forms() {
        let mut p_saveexec = scattering_sample(false);
        assert!(with_strip(true, || apply(&mut p_saveexec)));
        let insns = gfx10::decode(&p_saveexec.code).unwrap();
        assert_eq!(insns[0].name(), Some("s_mov_b64"));
        assert_eq!(insns[0].words, [0xbeca_047e]);

        let mut p_cmpx = scattering_sample(true);
        assert!(with_strip(true, || apply(&mut p_cmpx)));
        let insns = gfx10::decode(&p_cmpx.code).unwrap();
        assert_eq!(insns[0].name(), Some("s_nop"));
        assert_eq!(insns[0].words, [NOP]);
    }

    #[test]
    fn cache_flag_is_always_false_when_heat_haze_is_on() {
        assert!(!with_strip(false, || heat_haze_strip_applies(b"HeatHaze")));
    }
}
