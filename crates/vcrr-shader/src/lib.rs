//! Xbox Series shaders to host shaders.
//!
//! An Xbox Series shader is a standard DXBC container ([`dxbc`]). Its `DXIL`
//! part ([`dxil`]) may carry Xbox additions around the LLVM bitcode: an
//! `XDAT` table before it indexing blobs after it, among them `xbop`
//! (compiler options) and the zlib-compressed GFX10 code. The bitcode may use
//! console-only intrinsics, so the GFX10 code is translated in general.

pub mod bvh;
pub mod dxbc;
pub mod det;
pub mod dxil;
pub mod emit;
pub mod gfx10;
pub mod io;
pub mod ir;
pub mod native;
pub mod resource;
pub mod spill;
pub mod structure;
mod tile_alloc;

pub use dxbc::{Container, FourCC, Part};
pub use dxil::{DxilProgram, ShaderKind, XboxExtras};
pub use native::{
    HwStage, NativeProgram, ResourceType, RootParam, RootType, UsedResource, native_programs,
};

// Adapted from hodenbaer's #1505 (bbc4959765855a2c1938f800e5d4c37eae6aa3af).
/// Pipeline workers catch translation panics and reuse the thread. Restore
/// each temporary mode on unwind too, before another shader can inherit it.
pub(crate) fn with_translation_setting<T: Copy + 'static, R>(
    key: &'static std::thread::LocalKey<std::cell::Cell<T>>,
    value: T,
    f: impl FnOnce() -> R,
) -> R {
    struct Restore<'a, T: Copy>(&'a std::cell::Cell<T>, T);
    impl<T: Copy> Drop for Restore<'_, T> {
        fn drop(&mut self) {
            self.0.set(self.1);
        }
    }

    key.with(|cell| {
        let _restore = Restore(cell, cell.replace(value));
        f()
    })
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ShaderError {
    #[error("not a DXBC container")]
    NotDxbc,
    #[error("malformed shader: {0}")]
    Malformed(&'static str),
    #[error("GFX10 code at {offset:#x}: {reason}")]
    Isa { offset: usize, reason: &'static str },
    /// Valid code the translator cannot handle yet: an opcode name or a construct.
    #[error("GFX10 code at {offset:#x}: {what} is not supported")]
    Unsupported { offset: usize, what: &'static str },
}

include!(concat!(env!("OUT_DIR"), "/translator_digest.rs"));

/// The translator's own sources under `src/`, normalized into [`TRANSLATOR_DIGEST`]: what a
/// translation kept on disk is keyed by (`vcrr-gpu` `shader_cache`).
pub fn sources() -> &'static [&'static str] {
    SOURCE_LIST
}

/// Sources reached only by programs a gate in [`emit::rules_for`] admits: each one's
/// [`SCOPED_DIGESTS`] entry keys only those programs.
pub fn scoped_sources() -> &'static [&'static str] {
    SCOPED_SOURCE_LIST
}

/// The rules by hash tables, keyed by their values per program ([`emit::rules_for`]).
pub fn data_sources() -> &'static [&'static str] {
    DATA_SOURCE_LIST
}

/// Test-only and host-only sources that no translation runs.
pub fn aux_sources() -> &'static [&'static str] {
    AUX_SOURCE_LIST
}

/// The switches the translation of a shader reads (`VCRR_...`): part of
/// what a kept translation was made with.
pub const SWITCHES: &[&str] = &[
    "VCRR_AMD_FAST_FP",
    "VCRR_ABI_WIDE_LOADS",
    "VCRR_BLACKWELL_REG_OPT",
    "VCRR_BLACKWELL_REG_TABLE",
    "VCRR_BOUNDED_LOOPS",
    "VCRR_CASCADES_PAIRS",
    "VCRR_E3_DEMAND_SINK",
    "VCRR_E3_FMAD_CONTRACT",
    "VCRR_E3_LOAD_VEC_WIDE",
    "VCRR_E3_MESH_FOLD_DYN",
    "VCRR_E3_NATIVE_F16_EXT",
    "VCRR_E3_UNIFORM_VIEWID",
    "VCRR_EXCHANGE_ELIDE_OFF",
    "VCRR_SHADER_FIXES",
    "VCRR_EXEC_CLEANUP",
    "VCRR_W32_PRESSURE_HOIST",
    "VCRR_LEGACY_MUL_ZERO_SIGN",
    "VCRR_W32_PRESSURE_V2",
    "VCRR_NV_UNIFORM_SIZE_VIEW",
    "VCRR_F16_SSA",
    "VCRR_FLM_FMAD",
    "VCRR_W32_CBV_REMAT",
    "VCRR_LANE_GUARD_DEMAND",
    "VCRR_W4_BYTE_LOOP",
    "VCRR_W4_EARLY_COUNTS",
    "VCRR_MESH_GUARD_MERGE",
    "VCRR_W4_TABLE_SPAN",
    "VCRR_W4_CLIFF",
    "VCRR_CS_PROMO_CAP",
    "VCRR_CS_SPACE4_MIN_INSTS",
    "VCRR_GFX_ULDC_PS_S2_CAP",
    "VCRR_GFX_ULDC_S3",
    "VCRR_PS_SPACE4",
    "VCRR_PS_SPACE4_MAX_INPUTS",
    "VCRR_STATIC_VIEW_PROMO",
    "VCRR_CS_CANON_ROOT",
    "VCRR_CS_S23_SINGLE_BANK",
    "VCRR_CS_SINGLE_ROOT",
    "VCRR_FLAT_TABLE_ULDC",
    "VCRR_GFX_STATIC_SAMPLER_ROOT",
    "VCRR_HOST_MULTIPLIES",
    "VCRR_TABLE_VIEWS",
    "VCRR_HOST_NATIVE_16BIT",
    "VCRR_PROMO_CBV_ULDC",
    "VCRR_PROMO_WINDOW",
    "VCRR_QUAD_BRANCHES",
    "VCRR_QUAD_LIVE_CHEAP",
    "VCRR_ULDC_COMPUTE_ONLY",
    "VCRR_BVH_FENCES",
    "VCRR_COHERENT_VIEWS",
    "VCRR_F1_FAST_SCAN",
    "VCRR_F16_NATIVE",
    "VCRR_FAST_FP",
    "VCRR_FIXED_LDS_STORES",
    "VCRR_FLM3",
    "VCRR_FLM3_FAST",
    "VCRR_FLM3_LOADS",
    "VCRR_FMA_SPLIT",
    "VCRR_FOLD_PHI_FORWARDERS",
    "VCRR_FORWARD_RAW_LANES",
    "VCRR_GFX_REG_OPT",
    "VCRR_HAIR_SHADOWS",
    "VCRR_HEAP_FIRST_LANE",
    "VCRR_HEAP_NONUNIFORM",
    "VCRR_HOST_FLOAT",
    "VCRR_INTERP_HIGH_HALF",
    "VCRR_LICM_CBUF",
    "VCRR_LICM_CBUF_GUARD",
    "VCRR_RT_OWN_LANES",
    "VCRR_LIGHTING_GATES",
    "VCRR_LOOP_LIGHTING_GATES",
    "VCRR_LOOP_REPORT",
    "VCRR_MATERIAL_READS",
    "VCRR_MESH_EDGE_FLAGS",
    "VCRR_MESH_EXACT",
    "VCRR_NATIVE_F16",
    "VCRR_NEXTGEN_CODEGEN",
    "VCRR_NO_LIVE_QUADS",
    "VCRR_OPT_ACTIVE",
    "VCRR_OPT_BISECT",
    "VCRR_PIXEL_WAVE_SKIP",
    "VCRR_RR_RT_BLEND",
    "VCRR_RT_NVAPI_NATIVE",
    "VCRR_RT_SKIP_PROCEDURAL",
    "VCRR_SHADER_D2",
    "VCRR_SHADER_DENSE_USER_DATA",
    "VCRR_SHADER_FALLBACK",
    "VCRR_SHADER_LOOP_LIMIT",
    "VCRR_SHADER_OPT",
    "VCRR_SHADER_SINK_LCA",
    "VCRR_SHADER_TUNE_JSON",
    "VCRR_SINK_CERTAIN_LOADS",
    "VCRR_SITES_LOCAL",
    "VCRR_SITES_LOCAL_ONLY",
    "VCRR_SM120_PICKS",
    "VCRR_SOFTWARE_RT",
    "VCRR_SUN_LEAF_ALPHA",
    "VCRR_SUN_LEAF_LOD_SCALE",
    "VCRR_SUN_FULL_RATE",
    "VCRR_VOLUME_WAVE_RULES",
    "VCRR_SUN_TILE_PACK",
    "VCRR_SUN_LEAF_MIP0",
    "VCRR_SUN_NOISE",
    "VCRR_SUN_RR",
    "VCRR_SUN_RR_HISTORY",
    "VCRR_TILED_SHADOWS",
    "VCRR_TILED_SHADOWS_OPEN",
    "VCRR_TILE_ALLOC_PATCH",
    "VCRR_TILE_BALANCE_CLAMP",
    "VCRR_UNREAD_QUERY_STATE_DROP",
    "VCRR_USE_RECOMPUTE",
    "VCRR_191ECAED_WAVE32",
    "VCRR_WAVEC_BARRIERS",
    "VCRR_WAVEC_OPT",
    "VCRR_WAVE_FAST_SKIP",
    "VCRR_WAVE_SCALAR_TESTS",
    "VCRR_WIDE_JOINS_ANY_GROUP",
    "VCRR_WRITE_ONLY_LDS_STRIP",
];

const TYPED_SWITCHES: &[&str] = &[
    "VCRR_BVH_FENCES",
    "VCRR_CASCADES_PAIRS",
    "VCRR_COHERENT_VIEWS",
    "VCRR_CS_PROMO_CAP",
    "VCRR_F1_FAST_SCAN",
    "VCRR_FIXED_LDS_STORES",
    "VCRR_HAIR_SHADOWS",
    "VCRR_HEAP_FIRST_LANE",
    "VCRR_HOST_FLOAT",
    "VCRR_NO_LIVE_QUADS",
    "VCRR_RR_RT_BLEND",
    "VCRR_RT_NVAPI_NATIVE",
    "VCRR_RT_SKIP_PROCEDURAL",
    "VCRR_SHADER_DENSE_USER_DATA",
    "VCRR_SHADER_LOOP_LIMIT",
    "VCRR_SHADER_OPT",
    "VCRR_SHADER_TUNE_JSON",
    "VCRR_SITES_LOCAL",
    "VCRR_SITES_LOCAL_ONLY",
    "VCRR_SOFTWARE_RT",
    "VCRR_SUN_LEAF_ALPHA",
    "VCRR_SUN_LEAF_LOD_SCALE",
    "VCRR_SUN_FULL_RATE",
    "VCRR_VOLUME_WAVE_RULES",
    "VCRR_SUN_TILE_PACK",
    "VCRR_SUN_LEAF_MIP0",
    "VCRR_SUN_NOISE",
    "VCRR_SUN_RR",
    "VCRR_SUN_RR_HISTORY",
    "VCRR_TILED_SHADOWS",
    "VCRR_TILED_SHADOWS_OPEN",
    "VCRR_UNREAD_QUERY_STATE_DROP",
    "VCRR_WAVE_SCALAR_TESTS",
    "VCRR_WIDE_JOINS_ANY_GROUP",
    "VCRR_WRITE_ONLY_LDS_STRIP",
];

fn parse_bool_token(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn parse_env_or_opt_effective(raw: &str, opt_active: &str, opt_name: &str, default: bool) -> Option<Vec<u8>> {
    let opt_val = emit::parse_opt_active_flag_default(opt_active, opt_name, default);
    let effective = parse_bool_token(raw).unwrap_or(opt_val);
    (effective != opt_val).then(|| if effective { b"1".to_vec() } else { b"0".to_vec() })
}

fn normalize_switch_value(name: &str, raw_os: std::ffi::OsString, opt_active: &str) -> Option<Vec<u8>> {
    let raw = match raw_os.into_string() {
        Ok(s) => s,
        // Non-UTF-8 values cannot match ASCII tokens; preserve raw bytes conservatively.
        Err(orig) => return Some(orig.into_encoded_bytes()),
    };
    let trimmed = raw.trim();
    match name {
        // Default-ON switches accepting `0|off|false|no` (case-sensitive trim in readers).
        "VCRR_BOUNDED_LOOPS"
        | "VCRR_F16_NATIVE"
        | "VCRR_NATIVE_F16"
        | "VCRR_LICM_CBUF_GUARD"
        | "VCRR_RT_OWN_LANES"
        | "VCRR_SHADER_FALLBACK"
        | "VCRR_SHADER_D2"
        | "VCRR_SHADER_SINK_LCA" => {
            matches!(trimmed, "0" | "off" | "false" | "no").then(|| b"0".to_vec())
        }
        // Default-ON switches with case-insensitive `parse_bool_env` / `static_sampler_root_from`.
        "VCRR_CS_S23_SINGLE_BANK" | "VCRR_CS_SINGLE_ROOT" | "VCRR_GFX_STATIC_SAMPLER_ROOT" => {
            matches!(trimmed.to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")
                .then(|| b"0".to_vec())
        }
        // Default-OFF switch using `parse_bool_env(..., false)`.
        "VCRR_CS_CANON_ROOT"
        | "VCRR_QUAD_BRANCHES"
        | "VCRR_QUAD_LIVE_CHEAP"
        | "VCRR_FMA_SPLIT"
        | "VCRR_FLM3_LOADS" => {
            matches!(trimmed.to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes")
                .then(|| b"1".to_vec())
        }
        // Default-ON switches disabled only by exact `"0"`.
        "VCRR_TILE_ALLOC_PATCH" | "VCRR_TILE_BALANCE_CLAMP" => (raw == "0").then(|| b"0".to_vec()),
        // `VCRR_FLM3` defaults to `!W14-FINITE-LEGACY-MUL` (ON when `VCRR_OPT_ACTIVE` leaves it off).
        "VCRR_FLM3" => {
            if trimmed.is_empty() {
                return None;
            }
            let default_on = !emit::parse_opt_active_flag_default(
                opt_active,
                "W14-FINITE-LEGACY-MUL",
                false,
            );
            let on = !matches!(trimmed.to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no");
            (on != default_on).then(|| if on { b"1".to_vec() } else { b"0".to_vec() })
        }
        // `VCRR_E3_DEMAND_SINK` is default OFF, but explicit `0|off|false|no` ALSO suppresses
        // `STATIC_TUNE_TABLE` and `w4_cliff`, so `0` must stay distinct from unset.
        "VCRR_E3_DEMAND_SINK" => match parse_bool_token(trimmed) {
            Some(true) => Some(b"1".to_vec()),
            Some(false) => Some(b"0".to_vec()),
            None => None,
        },
        // `parse_env_or_opt_flag` switches (default ON).
        "VCRR_E3_FMAD_CONTRACT" => parse_env_or_opt_effective(&raw, opt_active, "E3-FMAD-CONTRACT", true),
        "VCRR_E3_MESH_FOLD_DYN" => parse_env_or_opt_effective(&raw, opt_active, "E3-MESH-FOLD-DYN", true),
        "VCRR_E3_NATIVE_F16_EXT" => parse_env_or_opt_effective(&raw, opt_active, "E3-NATIVE-F16-EXT", true),
        "VCRR_W32_PRESSURE_HOIST" => parse_env_or_opt_effective(&raw, opt_active, "W32-PRESSURE-HOIST", true),
        "VCRR_W32_PRESSURE_V2" => parse_env_or_opt_effective(&raw, opt_active, "W32-PRESSURE-V2", true),
        "VCRR_GFX_ULDC_S3" => parse_env_or_opt_effective(&raw, opt_active, "E3-GFX-ULDC-S3", true),
        // `parse_env_or_opt_flag` switches (default OFF).
        "VCRR_E3_LOAD_VEC_WIDE" => parse_env_or_opt_effective(&raw, opt_active, "E3-LOAD-VEC-WIDE", false),
        "VCRR_E3_UNIFORM_VIEWID" => parse_env_or_opt_effective(&raw, opt_active, "E3-UNIFORM-VIEWID", false),
        "VCRR_LEGACY_MUL_ZERO_SIGN" => parse_env_or_opt_effective(&raw, opt_active, "LEGACY-MUL-ZERO-SIGN", false),
        "VCRR_NV_UNIFORM_SIZE_VIEW" => parse_env_or_opt_effective(&raw, opt_active, "NV-UNIFORM-SIZE-VIEW", false),
        "VCRR_F16_SSA" => parse_env_or_opt_effective(&raw, opt_active, "F16-SSA", false),
        "VCRR_FLM_FMAD" => parse_env_or_opt_effective(&raw, opt_active, "FLM-FMAD", false),
        "VCRR_W32_CBV_REMAT" => parse_env_or_opt_effective(&raw, opt_active, "W32-CBV-REMAT", false),
        // `w4_switch!` switches: default OFF, enabled only by exact `1|on|true`.
        "VCRR_W4_BYTE_LOOP"
        | "VCRR_W4_EARLY_COUNTS"
        | "VCRR_MESH_GUARD_MERGE"
        | "VCRR_W4_TABLE_SPAN"
        | "VCRR_W4_CLIFF" => matches!(trimmed, "1" | "on" | "true").then(|| b"1".to_vec()),
        // `VCRR_MESH_EDGE_FLAGS`: default OFF, enabled only by exact `"1"`.
        "VCRR_MESH_EDGE_FLAGS" => (raw == "1").then(|| b"1".to_vec()),
        // `VCRR_LOOP_REPORT`: default OFF, `"0"` is equivalent to unset.
        "VCRR_LOOP_REPORT" => (raw != "0").then(|| b"1".to_vec()),
        // `VCRR_LICM_CBUF`: `u32`, default `1`.
        "VCRR_LICM_CBUF" => {
            let level = trimmed.parse::<u32>().unwrap_or(1);
            (level != 1).then(|| level.to_string().into_bytes())
        }
        "VCRR_GFX_ULDC_PS_S2_CAP" => trimmed.parse::<u8>().ok().map(|cap| cap.min(4).to_string().into_bytes()),
        // `VCRR_INTERP_HIGH_HALF`: default `Live` (`""|"1"|"on"` or unknown), `"0"|"off"` -> Off, `"report"` -> Report.
        "VCRR_INTERP_HIGH_HALF" => match trimmed.to_ascii_lowercase().as_str() {
            "0" | "off" => Some(b"0".to_vec()),
            "report" => Some(b"report".to_vec()),
            _ => None,
        },
        // `VCRR_MESH_EXACT`: default `Live` (`""|"1"|"on"`), `"report"`, `"verify"`, else Off.
        "VCRR_MESH_EXACT" => match trimmed.to_ascii_lowercase().as_str() {
            "" | "1" | "on" => None,
            "report" => Some(b"report".to_vec()),
            "verify" => Some(b"verify".to_vec()),
            _ => Some(b"0".to_vec()),
        },
        // `VCRR_BLACKWELL_REG_OPT`: default OFF (`""|"0"|"off"|"false"|"no"|"stock"`), `"auto"|"1"|"on"|"true"|"yes"` -> `"auto"`.
        "VCRR_BLACKWELL_REG_OPT" => match trimmed.to_ascii_lowercase().as_str() {
            "" | "0" | "off" | "false" | "no" | "stock" => None,
            "auto" | "1" | "on" | "true" | "yes" => Some(b"auto".to_vec()),
            other => Some(other.as_bytes().to_vec()),
        },
        // `VCRR_SHADER_FIXES` (CMP-H C5): not typed, because it changes every program the fixes touch.
        // Unset, `1` or no known name keys nothing; else the skipped names, in one order.
        "VCRR_SHADER_FIXES" => emit::skipped_fixes_key(trimmed),
        // Non-boolean / token / path switches keep their raw value.
        _ => Some(raw.into_bytes()),
    }
}

/// The set [`SWITCHES`] a kept translation is keyed by, normalized by each reader's
/// effective behavior so setting a boolean/default switch to its own default (`1`/`on`/`true`
/// for default-ON, `0`/`off`/`false` for default-OFF) produces the exact same key as unset.
pub fn switch_values(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Vec<(&'static str, Vec<u8>)> {
    let opt_active = var("VCRR_OPT_ACTIVE")
        .and_then(|v| v.into_string().ok())
        .unwrap_or_default();
    SWITCHES
        .iter()
        .filter(|name| !TYPED_SWITCHES.contains(name))
        .filter_map(|&name| {
            let val = var(name)?;
            let normalized = normalize_switch_value(name, val, &opt_active)?;
            Some((name, normalized))
        })
        .collect()
}

#[cfg(test)]
mod switch_tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::ffi::OsString;

    fn values(set: &[(&str, &str)]) -> Vec<(&'static str, Vec<u8>)> {
        let env: BTreeMap<String, OsString> = set.iter().map(|(k, v)| ((*k).to_owned(), OsString::from(v))).collect();
        switch_values(|name| env.get(name).cloned())
    }

    #[test]
    fn the_shader_fixes_word_keys_only_what_it_skips() {
        let name = "VCRR_SHADER_FIXES";
        assert!(SWITCHES.contains(&name) && !TYPED_SWITCHES.contains(&name));
        for same_as_unset in ["", "1", "on", "F3"] {
            assert!(values(&[(name, same_as_unset)]).is_empty(), "{same_as_unset:?}");
        }
        assert_eq!(values(&[(name, "f6, F2")]), [(name, b"F2,F6".to_vec())]);
        assert_eq!(values(&[(name, "F2,F6")]), values(&[(name, "F6;f2")]));
        assert_ne!(values(&[(name, "0")]), values(&[(name, "F2")]));
    }

    #[test]
    fn typed_switches_are_switches() {
        for name in TYPED_SWITCHES {
            assert!(SWITCHES.contains(name), "{name}");
        }
    }

    #[test]
    fn unset_and_default_typed_switches_key_alike_and_raw_ones_key_by_value() {
        assert!(values(&[]).is_empty());
        for name in TYPED_SWITCHES {
            assert!(values(&[(name, "1")]).is_empty(), "{name}");
        }
        // Default-ON switches set to their default (`1`/`on`/`true`/`yes`) key identically to unset.
        for default_on in [
            "VCRR_FLM3",
            "VCRR_CS_S23_SINGLE_BANK",
            "VCRR_CS_SINGLE_ROOT",
            "VCRR_SHADER_D2",
            "VCRR_W32_PRESSURE_HOIST",
            "VCRR_SHADER_SINK_LCA",
            "VCRR_LICM_CBUF_GUARD",
            "VCRR_RT_OWN_LANES",
            "VCRR_SHADER_FALLBACK",
        ] {
            for spelling in ["1", "on", "true", "yes"] {
                assert!(
                    values(&[(default_on, spelling)]).is_empty(),
                    "{default_on}={spelling} must normalize to unset"
                );
            }
            assert_eq!(
                values(&[(default_on, "0")]),
                [(default_on, b"0".to_vec())],
                "{default_on}=0 must produce canonical off key"
            );
            assert_eq!(
                values(&[(default_on, "off")]),
                values(&[(default_on, "0")]),
                "{default_on}=off must match =0"
            );
        }
        assert!(values(&[("VCRR_FLM3", "")]).is_empty());
        assert_eq!(values(&[("VCRR_NOT_A_SWITCH", "1")]), values(&[]));
        for dense in ["0", "1", "off"] {
            assert!(values(&[("VCRR_SHADER_DENSE_USER_DATA", dense)]).is_empty(), "{dense}");
        }
        // Only non-default values appear in switch_values.
        let both = values(&[("VCRR_SHADER_SINK_LCA", "0"), ("VCRR_CS_SINGLE_ROOT", "1")]);
        assert_eq!(both, [("VCRR_SHADER_SINK_LCA", b"0".to_vec())]);
        let both_off = values(&[("VCRR_SHADER_SINK_LCA", "0"), ("VCRR_CS_SINGLE_ROOT", "0")]);
        assert_eq!(both_off, [("VCRR_CS_SINGLE_ROOT", b"0".to_vec()), ("VCRR_SHADER_SINK_LCA", b"0".to_vec())]);
    }

    #[test]
    fn switches_that_are_off_unset_key_only_when_on() {
        for name in ["VCRR_QUAD_LIVE_CHEAP", "VCRR_FMA_SPLIT", "VCRR_FLM3_LOADS"] {
            assert!(values(&[(name, "0")]).is_empty(), "{name}");
            assert!(values(&[(name, "off")]).is_empty(), "{name}");
            assert_eq!(values(&[(name, "ON")]), [(name, b"1".to_vec())]);
        }
    }

    #[test]
    fn the_exchange_elision_list_keys_by_value_and_unset_is_today() {
        let name = "VCRR_EXCHANGE_ELIDE_OFF";
        assert!(values(&[]).is_empty());
        assert_eq!(values(&[(name, "all")]), [(name, b"all".to_vec())]);
        assert_ne!(values(&[(name, "all")]), values(&[(name, "0273 7aba304c298a")]));
    }

    #[test]
    fn host_dependent_ps_space2_cap_keys_every_explicit_cap_apart_from_unset() {
        let name = "VCRR_GFX_ULDC_PS_S2_CAP";
        for (raw, key) in [("0", "0"), ("4", "4"), (" 2 ", "2"), ("9", "4")] {
            assert_eq!(values(&[(name, raw)]), [(name, key.as_bytes().to_vec())], "{name}={raw:?}");
        }
        assert!(values(&[(name, "")]).is_empty());
        assert!(values(&[(name, "auto")]).is_empty());
    }
}

#[cfg(test)]
mod translation_setting_tests {
    use std::cell::Cell;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    thread_local! {
        static TEST_SETTING: Cell<u32> = const { Cell::new(7) };
    }

    #[test]
    fn with_translation_setting_restores_on_return_and_unwind() {
        assert_eq!(TEST_SETTING.get(), 7);
        let out = crate::with_translation_setting(&TEST_SETTING, 42, || {
            assert_eq!(TEST_SETTING.get(), 42);
            let inner = catch_unwind(AssertUnwindSafe(|| {
                crate::with_translation_setting(&TEST_SETTING, 99, || {
                    assert_eq!(TEST_SETTING.get(), 99);
                    panic!("unwind inside nested setting");
                });
            }));
            assert!(inner.is_err());
            assert_eq!(TEST_SETTING.get(), 42);
            123
        });
        assert_eq!(out, 123);
        assert_eq!(TEST_SETTING.get(), 7);
    }

    #[test]
    fn ir_translation_settings_restore_on_unwind() {
        assert!(!crate::ir::stall_guard_off());
        assert!(!crate::ir::gone_on());
        assert!(!crate::ir::loops_open());

        let r = catch_unwind(AssertUnwindSafe(|| {
            crate::ir::without_stall_guard(|| {
                assert!(crate::ir::stall_guard_off());
                crate::ir::note_still_wide();
                panic!("stall guard unwind");
            })
        }));
        assert!(r.is_err());
        assert!(!crate::ir::stall_guard_off());
        let (_, wide_after) = crate::ir::without_stall_guard(|| ());
        assert!(!wide_after);

        let r = catch_unwind(AssertUnwindSafe(|| {
            crate::ir::with_gone(true, || {
                assert!(crate::ir::gone_on());
                panic!("gone unwind");
            })
        }));
        assert!(r.is_err());
        assert!(!crate::ir::gone_on());

        let r = catch_unwind(AssertUnwindSafe(|| {
            crate::ir::with_loops_open(true, || {
                assert!(crate::ir::loops_open());
                panic!("loops_open unwind");
            })
        }));
        assert!(r.is_err());
        assert!(!crate::ir::loops_open());
    }
}
