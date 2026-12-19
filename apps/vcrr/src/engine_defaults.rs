//! The engine's tuned defaults: the switches the measured build runs with on Windows, set here so every way of
//! starting vcrr.exe (the launcher, `series-x.cmd`, a shell) gets them. A switch already set in the environment
//! wins, so any one can still be changed for a test.

/// `(switch, default)`, applied before anything reads them.
pub(crate) const DEFAULTS: &[(&str, &str)] = &[
    ("VCRR_RT_OWN_COMPACTION", "1"),
    ("VCRR_TABLE_MEMO", "1"),
    ("VCRR_BUDGET_ZERO_AT_CLOSE", "1"),
    ("VCRR_DEEP_BARRIERS", "1"),
    ("VCRR_DISCARD_ZERO", "auto"),
    ("VCRR_GUEST_LARGE_PAGES", "auto"),
    ("VCRR_PLANE_MAIN_HEAP", "1"),
    ("VCRR_W4_GUEST_READ_FAST", "1"),
    ("VCRR_W4_STAGE_ELIDE", "1"),
    ("VCRR_W4_PLACED_SRV_CACHE", "1"),
    ("VCRR_COPY_MEMO", "0"),
    ("VCRR_DESC_WAIT_ON_ADDR", "0"),
    ("VCRR_SENDPREP", "0"),
    ("VCRR_PACKFILE_CACHE", "1"),
    ("VCRR_CARD_CLOCK", "0"),
    ("VCRR_XMEM_LAZY_COMMIT", "1"),
    ("VCRR_DEFERRED_DRAIN", "1"),
    ("VCRR_PREWARM_TIER", "full"),
    ("VCRR_KEEP_DRAWN_PIPELINES", "1"),
    ("VCRR_KEEP_LASTING_PIPELINES", "0"),
    ("VCRR_SHADER_DENSE_USER_DATA", "1"),
    ("VCRR_S3_FAST_CLEAR", "1"),
    ("VCRR_V2_DESC_FAST", "1"),
    ("VCRR_V2_BIND_DEDUP", "1"),
    ("VCRR_V2_NARROW_RT_BARRIERS", "1"),
    ("VCRR_V2_ALLOC_RECYCLE", "1"),
    ("VCRR_JOINWAKE_5DF640", "1"),
    ("VCRR_JOIN_WAKE", "1"),
    ("VCRR_MAIN_PRIO", "1"),
    ("VCRR_SMT_POLICY", "prio"),
    ("VCRR_SUBRENDER_UNLOCK_WAKE", "1"),
    ("VCRR_BOOST_CAP", "1"),
    ("VCRR_PHASE_AWARE_SPIN", "1"),
    ("VCRR_SYSDEP_EXACT_WAKE", "1"),
    ("VCRR_SYSDEP_LINKED_RECHECK", "1"),
    ("VCRR_FIX_BOUND_SPLIT_RENDER_RES", "0"),
    ("VCRR_BUFFER_SEQ_ISOLATE", "1"),
    ("VCRR_TEXEVENTS_OURS_ASYNC", "0"),
    ("VCRR_MIPS_FAST_EMPTY_DRAIN", "1"),
    ("VCRR_GPU_UNTILE_SW4KB", "0"),
    ("VCRR_HOST_BOUNDED_REAP", "1"),
    ("VCRR_REGIONS_SEQLOCK", "1"),
    ("VCRR_WCDEMAND_FAST", "1"),
    ("VCRR_HOST_OFFLOCK_PREP", "0"),
    ("VCRR_SUBMIT_PHASE_CLOCKS", "0"),
    ("VCRR_RECOMP_TUPDATE_OPT", "0"),
    ("VCRR_TUPDATE_JOB_TRACE", "0"),
    ("VCRR_DSTORAGE_FAST_EMPTY_PROBE", "1"),
    ("VCRR_DSTORAGE_SKIP_EMPTY_WAKE", "1"),
    ("VCRR_DRAW_BORROW_FED", "1"),
    ("VCRR_READONLY_EXTENT_CACHE", "0"),
    ("VCRR_DSTORAGE_LOW_IO_PRIO", "1"),
    ("VCRR_NATIVE_FENCE_WAIT", "0"),
    ("VCRR_FILL_AT_CLOSE", "0"),
    ("VCRR_PSO_IDLE_HYDRATE", "1"),
    ("VCRR_LIGHTING_SPLIT_4WAY", "1"),
    ("VCRR_INFLATE_CACHE_MB", "192"),
    ("VCRR_DXCACHE_WS_TRIM", "once"),
    ("VCRR_DXCACHE_MAX_AGE_S", "95"),
    ("VCRR_REPLACE_SIG_GUARD", "1"),
    ("VCRR_CS_S23_SINGLE_BANK", "1"),
    ("VCRR_CS_SINGLE_ROOT", "1"),
    ("VCRR_PROMO_FAST_USE_AT", "1"),
    ("VCRR_DESC_READ_YIELD", "1"),
    ("VCRR_TTAS_SPIN_CAP", "1024"),
    ("VCRR_FLM3", "1"),
    ("VCRR_SHADER_D2", "1"),
    ("VCRR_W32_PRESSURE_HOIST", "1"),
    ("VCRR_SWAPCHAIN_BUFFERS", "3"),
    ("VCRR_HELD_LATELY_64", "1"),
    ("VCRR_SINGLE_READ_STAND", "1"),
    ("VCRR_XMA_SIMD", "1"),
    ("VCRR_INPLACE", "0"),
    ("VCRR_HEAP_AHEAD", "0"),
    ("VCRR_RECOMP", "0"),
    ("VCRR_DLSS_REACTIVE", "0"),
    ("VCRR_ANISO_16", "1"),
    ("VCRR_HAIR_TILE_SHADOWS", "1"),
    ("VCRR_TEXTURE_BIAS", "auto"),
    ("VCRR_STREAM_POOL_12G", "0"),
    ("VCRR_SHADER_REPLACE", "off"),
    ("VCRR_LOD_SCALE_DEFAULT", "1.00"),
    ("VCRR_RT_ULTRA", "off"),
    ("VCRR_RT_Q3_PROBES", "32"),
    ("VCRR_RT_EXPERIMENTAL", "off"),
    ("VCRR_DLSS_PRESET", "k"),
    ("VCRR_REFLEX_SLEEP", "0"),
];

/// Sets each [`DEFAULTS`] switch the environment does not set already. Called first in `main`, before any
/// thread starts.
pub(crate) fn apply() {
    for &(key, value) in DEFAULTS {
        if std::env::var_os(key).is_none() {
            // SAFETY: called at the top of `main`, before any other thread exists.
            unsafe { std::env::set_var(key, value) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DEFAULTS;

    #[test]
    fn every_default_is_a_vcrr_switch_named_once() {
        let mut seen = std::collections::HashSet::new();
        for &(key, _) in DEFAULTS {
            assert!(key.starts_with("VCRR_"), "{key}");
            assert!(seen.insert(key), "{key} twice");
        }
        assert!(DEFAULTS.contains(&("VCRR_REFLEX_SLEEP", "0")));
        assert!(DEFAULTS.contains(&("VCRR_TEXEVENTS_OURS_ASYNC", "0")));
    }
}
