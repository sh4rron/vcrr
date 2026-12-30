//! Xbox Series shaders to host shaders.
//!
//! An Xbox Series shader is a standard DXBC container ([`dxbc`]). Its `DXIL`
//! part ([`dxil`]) may carry Xbox additions around the LLVM bitcode: an
//! `XDAT` table before it indexing blobs after it, among them `xbop`
//! (compiler options) and the zlib-compressed GFX10 code. The bitcode may use
//! console-only intrinsics, so the GFX10 code is translated in general.

pub mod bvh;
pub mod dxbc;
pub mod dxil;
pub mod emit;
pub mod gfx10;
pub mod io;
pub mod ir;
pub mod native;
pub mod resource;
pub mod spill;
pub mod structure;
pub mod tile_alloc;

pub use dxbc::{Container, FourCC, Part};
pub use dxil::{DxilProgram, ShaderKind, XboxExtras};
pub use native::{
    HwStage, NativeProgram, ResourceType, RootParam, RootType, UsedResource, native_programs,
};

// Adapted from hodenbaer's #1505 (bbc4959765855a2c1938f800e5d4c37eae6aa3af).
/// Pipeline workers catch translation panics and reuse the thread. Restore
/// each temporary mode on unwind too, before another shader can inherit it.
fn with_translation_setting<T: Copy + 'static, R>(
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

/// The translator's own sources, by which translations kept on disk tell
/// whether this translator made them (`vcrr-gpu` `shader_cache`): a
/// rebuild that changed no file here keeps them (the fork vcrr-amd,
/// 4436f8f1). Every source file of the crate but the data files of the
/// rules by hash (`emit/by_hash/*.rs` and `emit/sites/table.rs`, the
/// tables read by the code of `emit::by_hash` and `emit::sites`): each
/// translation is kept by what of them applies to its program instead
/// ([`emit::rules_for`]). The rounded point sampler list is also part of
/// the translator identity to invalidate cached sampling decisions.
pub fn sources() -> &'static [&'static str] {
    &[
        include_str!("bvh.rs"),
        include_str!("dxbc.rs"),
        include_str!("dxil.rs"),
        include_str!("emit/abi.rs"),
        include_str!("emit/alike.rs"),
        include_str!("emit/bitcode.rs"),
        include_str!("emit/bitcode/d2.rs"),
        include_str!("emit/bitcode/lds_preload.rs"),
        include_str!("emit/bitcode/load_vec.rs"),
        include_str!("emit/bitcode/loops.rs"),
        include_str!("emit/bitcode/mesh_fold.rs"),
        include_str!("emit/bitcode/opt.rs"),
        include_str!("emit/bitcode/opt/amd_branches.rs"),
        include_str!("emit/bitcode/opt/bitcode_passes.rs"),
        include_str!("emit/bitcode/opt/bounded_loops.rs"),
        include_str!("emit/bitcode/opt/cbv_remat.rs"),
        include_str!("emit/bitcode/opt/finite_legacy_mul.rs"),
        include_str!("emit/bitcode/opt/flm3.rs"),
        include_str!("emit/bitcode/opt/flm_bounds.rs"),
        include_str!("emit/bitcode/opt/gfx_flow.rs"),
        include_str!("emit/bitcode/opt/guarded.rs"),
        include_str!("emit/bitcode/opt/guarded_facts.rs"),
        include_str!("emit/bitcode/opt/half_lanes.rs"),
        include_str!("emit/bitcode/opt/lanes.rs"),
        include_str!("emit/bitcode/opt/mesh_fold_v2.rs"),
        include_str!("emit/bitcode/opt/pressure.rs"),
        include_str!("emit/bitcode/opt/promoted_rows.rs"),
        include_str!("emit/bitcode/opt/trial.rs"),
        include_str!("emit/bitcode/opt/widen.rs"),
        // A single-wave compute group with a divergent loop barrier can need
        // lane pairs even without an entry in the rules by hash.
        include_str!("emit/bitcode/pairs.rs"),
        include_str!("emit/bitcode/pass.rs"),
        include_str!("emit/bitcode/reuse.rs"),
        include_str!("emit/bitcode/structural.rs"),
        include_str!("emit/bitcode/uniform_analysis.rs"),
        include_str!("emit/bitcode/uniformity.rs"),
        include_str!("emit/bitcode/verify.rs"),
        include_str!("emit/by_hash.rs"),
        include_str!("emit/by_hash/rounded_point_samples.rs"),
        include_str!("emit/const_fold.rs"),
        include_str!("emit/container.rs"),
        include_str!("emit/counted.rs"),
        include_str!("emit/exchanges.rs"),
        include_str!("emit/f16native.rs"),
        include_str!("emit/halves.rs"),
        include_str!("emit/hdr_join.rs"),
        include_str!("emit/host.rs"),
        include_str!("emit/interphigh.rs"),
        include_str!("emit/intersect.rs"),
        include_str!("emit/lower.rs"),
        include_str!("emit/lower/perm.rs"),
        include_str!("emit/lower/rr_raw.rs"),
        include_str!("emit/made.rs"),
        include_str!("emit/meshcounts.rs"),
        include_str!("emit/meshexact.rs"),
        include_str!("emit/mod.rs"),
        include_str!("emit/own_bits.rs"),
        include_str!("emit/postfx.rs"),
        include_str!("emit/rect.rs"),
        include_str!("emit/rayquery.rs"),
        include_str!("emit/sampler.rs"),
        include_str!("emit/shader.rs"),
        include_str!("emit/shader/nonuniform.rs"),
        include_str!("emit/sites.rs"),
        include_str!("emit/sites/derive.rs"),
        include_str!("emit/sites/local.rs"),
        include_str!("emit/store_provenance.rs"),
        include_str!("emit/threading.rs"),
        include_str!("emit/tile_balance.rs"),
        include_str!("emit/validator.rs"),
        include_str!("emit/wave.rs"),
        include_str!("gfx10/fields.rs"),
        include_str!("gfx10/mod.rs"),
        include_str!("gfx10/opcodes.rs"),
        include_str!("gfx10/sp3.rs"),
        include_str!("io.rs"),
        include_str!("ir.rs"),
        include_str!("lib.rs"),
        include_str!("native.rs"),
        include_str!("resource.rs"),
        include_str!("spill.rs"),
        include_str!("structure.rs"),
        include_str!("tile_alloc.rs"),
    ]
}

/// The switches the translation of a shader reads (`VCRR_...`): part of
/// what a kept translation was made with. The screen effect options
/// (`VCRR_DEPTH_OF_FIELD`, `VCRR_VIGNETTE`, `VCRR_DARK_EDGES` and their `F10`
/// rows) are not among them: the translator reads none of them, `vcrr-gpu`'s
/// `shader_cache` takes them from the settings and keys only the programs they change
/// ([`emit::with_postfx_strips`]). Both caches include the effective
/// [`emit::shader_opt`] mask directly, so `VCRR_AMD_FAST_FP` changes their
/// keys only through that mask.
pub const SWITCHES: &[&str] = &[
    "VCRR_ABI_WIDE_LOADS",
    "VCRR_ADA_FEEDBACK",
    "VCRR_BINDLESS_WIDE",
    "VCRR_BOUNDED_ROOT_BYTES",
    "VCRR_BUNDLE_TABLE_SRVS",
    "VCRR_BVH_FENCES",
    "VCRR_CLASSIFIER_UINT",
    "VCRR_COMPACT_TABLES",
    "VCRR_LEGACY_MUL_FAST",
    "VCRR_PASS_METADATA",
    "VCRR_SUN_TILE_PACK",
    "VCRR_COHERENT_VIEWS",
    "VCRR_DEAD_CHAN_NARROW",
    "VCRR_DEDUP_QUAD_LANES",
    "VCRR_EARLY_DEPTH_RECOVER",
    "VCRR_EXACT_VIEW_ID",
    "VCRR_EXEC_CLEANUP",
    "VCRR_EXEC_EDGES",
    "VCRR_F1_FAST_SCAN",
    "VCRR_F16_EXPAND",
    "VCRR_F16_NATIVE",
    "VCRR_FIXED_LDS_STORES",
    "VCRR_FORWARD_RAW_LANES",
    "VCRR_GFX10_IDIOMS",
    "VCRR_GFX_REG_OPT",
    "VCRR_HALF_INDEX",
    "VCRR_HEAP_FIRST_LANE",
    "VCRR_HEAP_NONUNIFORM",
    "VCRR_INPUT_CASTS",
    "VCRR_INTERP_HIGH_HALF",
    "VCRR_JOINED_TABLES",
    "VCRR_LIGHTING_GATES",
    "VCRR_LOAD_VEC_CLAMP",
    "VCRR_LOAD_VEC_MIXED",
    "VCRR_LOCAL_INPUTS",
    "VCRR_LOCAL_LANE_READS",
    "VCRR_LOOP_LIGHTING_GATES",
    "VCRR_LOOP_REPORT",
    "VCRR_LOOP_SHAPE",
    "VCRR_LOOP_SHAPE_DEMOTE",
    "VCRR_LOOP_SHAPE_OFF",
    "VCRR_MATERIAL_READS",
    "VCRR_MESH_EDGE_FLAGS",
    "VCRR_MESH_EXACT",
    "VCRR_MESH_THREAD_BOUNDS",
    "VCRR_NEXTGEN_CODEGEN",
    "VCRR_NO_LIVE_QUADS",
    "VCRR_PACKED_SHIFTS",
    "VCRR_PAIRED_SHADOWS",
    "VCRR_PINGPONG_EXCHANGE",
    "VCRR_PIXEL_WAVE_SKIP",
    "VCRR_PLAIN_INTS",
    "VCRR_PROMOTE_BINDINGS",
    "VCRR_PROMOTE_CBVS",
    "VCRR_PROMOTE_SAMPLERS",
    "VCRR_PROMOTE_SRVS",
    "VCRR_PROMOTE_TABLE_SRVS",
    "VCRR_PROMOTE_TABLE_UAVS",
    "VCRR_PS_UNIFORM_SKIP",
    "VCRR_REMATERIALIZE",
    "VCRR_ROOT_BUDGET_GUARD",
    "VCRR_SCHED_LOADS",
    "VCRR_SHADER_LOOP_LIMIT",
    "VCRR_SHADER_OPT",
    "VCRR_SHADOW_CS_RELIEF",
    "VCRR_STAGE_WEIGHTS",
    "VCRR_UNIFIED_ABI_PLANNER",
    "VCRR_UNREAD_QUERY_STATE_DROP",
    "VCRR_VS_ROOT_PACK",
    "VCRR_WAVE32_INTRINSICS",
    "VCRR_WAVE_FAST_SKIP",
    "VCRR_WAVE_SCALAR_TESTS",
    "VCRR_WAVE_UNIFORM_OPT",
    "VCRR_W11C_DXIL_OPT",
    "VCRR_WIDEN_32_GROUPS",
    // Native 4K FPS Wave 1 compiler passes (ports from upstream v0.6.1, GPL-3.0-or-later)
    "VCRR_BOUNDED_LOOPS",
    "VCRR_D2_OPT",
    "VCRR_FLM3",
    "VCRR_GFX_FLOW",
    "VCRR_HALF_LANES",
    "VCRR_LDS_PRELOAD",
    "VCRR_LOAD_VEC_ALIGN",
    "VCRR_MESH_FOLD",
    "VCRR_REUSE_OPT",
    "VCRR_T253_BYPASS",
    "VCRR_TILE_BALANCE_CLAMP",
    "VCRR_W32_CBV_REMAT",
    // Native 4K FPS Wave 2 (upstream shader fixes + safety/tune profiles)
    "VCRR_JOIN_EDGES",
    "VCRR_LOOP_EXIT",
    "VCRR_PROMOTED_CBV_SHIFT",
    "VCRR_UNIFORM_FIRST_LANE",
    "VCRR_SOUND_LEGACY_MULS",
    "VCRR_FINITE_BLOOM",
    "VCRR_DECAL_FINITE_MATH",
    "VCRR_TUNE_PROFILES",
    // Native 4K FPS Wave 3 (upstream exchanges/perm/guarded_facts/uniformity/by_hash/const_fold)
    "VCRR_EXCHANGE_GATHER",
    "VCRR_GUARDED_FACTS",
    "VCRR_UNIFORM_ANALYSIS",
    "VCRR_RT_OPAQUE",
    "VCRR_PERM_SHORT",
    // Native 4K FPS Wave 4 (upstream native F16, ULDC, bitcode_passes, sink/hoist/cliff, tune_table, sites, uber_spec, canon)
    "VCRR_NATIVE_F16",
    "VCRR_E3_NATIVE_F16_EXT",
    "VCRR_F16_SSA",
    "VCRR_GFX_ULDC_S3",
    "VCRR_PROMO_CBV_ULDC",
    "VCRR_FLAT_TABLE_ULDC",
    "VCRR_GFX_STATIC_SAMPLER_ROOT",
    "VCRR_NV_UNIFORM_SIZE_VIEW",
    "VCRR_SHADER_SINK_LCA",
    "VCRR_E3_DEMAND_SINK",
    "VCRR_W32_PRESSURE_HOIST",
    "VCRR_W32_PRESSURE_V2",
    "VCRR_W4_CLIFF",
    "VCRR_E3_FMAD_CONTRACT",
    "VCRR_E3_MESH_FOLD_DYN",
    "VCRR_MESH_GUARD_MERGE",
    "VCRR_LICM_CBUF",
    "VCRR_BITCODE_PASSES",
    "VCRR_SHADER_TUNE_JSON",
    "VCRR_SITES_DERIVE",
    "VCRR_SITES_LOCAL",
    "VCRR_UBER_CONSTS_SPEC",
    "VCRR_CS_CANON_ROOT",
    "VCRR_CS_SINGLE_ROOT",
    "VCRR_CS_S23_SINGLE_BANK",
    // Native 4K FPS Wave 5 (upstream RR RT blend, W4 byte/early/span, E3 load_vec_wide/uniform_viewid)
    "VCRR_RR_RT_BLEND",
    "VCRR_W4_BYTE_LOOP",
    "VCRR_W4_EARLY_COUNTS",
    "VCRR_W4_TABLE_SPAN",
    "VCRR_E3_LOAD_VEC_WIDE",
    "VCRR_E3_UNIFORM_VIEWID",
    // upstream v0.6.3 CS_SortRayTiles: LDS scan behind lane loops, limits at loop exits
    "VCRR_LDS_SCAN",
    "VCRR_GUARD_EXITS",
];

/// Keep the paired-code allocator fallback and the three paired shadow routes
/// independently reversible via `VCRR_PAIRED_SHADOWS=0` (adapted from
/// @frizzynero / nerofrizzy/Whiskey v0.1.1).
pub(crate) fn paired_shadows() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        !std::env::var("VCRR_PAIRED_SHADOWS")
            .is_ok_and(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "0" | "false" | "off"))
    })
}

#[cfg(test)]
mod sources_completeness_tests {
    use std::path::{Path, PathBuf};

    fn collect_rs(dir: &Path, root: &Path, out: &mut Vec<String>) {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                collect_rs(&path, root, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let rel = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push(rel);
            }
        }
    }

    #[test]
    fn sources_includes_emit_abi_and_every_non_table_translator_file() {
        let src_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        collect_rs(&src_root, &src_root, &mut files);
        let listed = super::sources();
        // Explicitly verify the new promoted-ABI planner is hashed into shader cache keys.
        let abi_src = std::fs::read_to_string(src_root.join("emit/abi.rs")).unwrap();
        assert!(
            listed.iter().any(|&s| s == abi_src),
            "vcrr_shader::sources() must include emit/abi.rs"
        );
        for rel in files {
            // Excluded per sources() contract: per-hash rule tables and test-only files.
            if rel.starts_with("emit/by_hash/")
                || rel == "emit/sites/table.rs"
                || rel.starts_with("emit/sites/table/")
                || rel.ends_with("_tests.rs")
                || rel.ends_with("/tests.rs")
            {
                continue;
            }
            let content = std::fs::read_to_string(src_root.join(&rel)).unwrap();
            assert!(
                listed.iter().any(|&s| s == content),
                "vcrr_shader::sources() is missing {rel}"
            );
        }
    }
}
