//! Opt-in sun (CSM) and nighttime local-light shadow tuning for the verified retail build.
//!
//! Adapted from `Peacerabbit/sun-shadow-fix` (v0.8.1-shadowfix-3, GPL-3.0-or-later):
//! - `VCRR_SHADOW_FIX=1`: enables the zero-pop-in sharp sun + night shadow preset
//!   (`3072x12288` CSM, `lambda=0.78`, no dynamic half-res fallback on `+0x03282450` only,
//!   full-frustum Cascade 0, `1024`-base night local atlas, `2.50x` local bubble, no Tier 3->2
//!   bubble demotion, `2.5x` local tier proximity boost).
//! - Individual overrides (`VCRR_CSM_RES`, `VCRR_CSM_LAMBDA`, `VCRR_CSM_NO_HALFRES`,
//!   `VCRR_CSM_FULL_FRUSTUM`, `VCRR_LOCAL_RES`, `VCRR_LOCAL_NO_DEMOTE`,
//!   `VCRR_LOCAL_TIER_BOOST`, `VCRR_LOCAL_BUBBLE_SCALE`) work standalone or override the preset
//!   (including `0` / `off` / `stock` to disable a single piece).
//! - When neither the preset nor any individual knob is enabled, zero patches or detours are
//!   installed.
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

const RETAIL_BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

// Retail build CSM resolution table (.rdata) read by `ComputeDirectionalShadowRes` (+0x01CE8BB0):
// `[low=1536, medium=1280, high=2048, ultra=4096]`. Texture size is `(res, res * 4)`.
const CSM_RES_TABLE_RVA: usize = 0x063D_EFF8;
const CSM_RES_TABLE_STOCK: [u8; 16] = [
    0x00, 0x06, 0x00, 0x00, // low    = 1536
    0x00, 0x05, 0x00, 0x00, // medium = 1280
    0x00, 0x08, 0x00, 0x00, // high   = 2048
    0x00, 0x10, 0x00, 0x00, // ultra  = 4096
];

// Retail build `ApplyPSSMSplits(lambda: f32)` (+0x00CC1690) and its 5 live cascade split floats.
const CSM_PSSM_RVA: usize = 0x00CC_1690;
const CSM_PSSM_ENTRY: [u8; 12] = [
    0x41, 0x56, // push r14
    0x56, // push rsi
    0x57, // push rdi
    0x53, // push rbx
    0x48, 0x81, 0xEC, 0xC8, 0x01, 0x00, 0x00, // sub rsp, 0x1C8
];
const CSM_SPLITS_RVA: usize = 0x084D_DB40;

// Retail build `ShouldUseHalfResShadows(mgr) -> bool` (+0x03282450), sole caller +0x0146E483.
// Returning 0 solely here keeps CSM on the full-res target with zero side effects on culling.
const CSM_HALFRES_RVA: usize = 0x0328_2450;
const CSM_HALFRES_ENTRY: [u8; 6] = [
    0x56, // push rsi
    0x57, // push rdi
    0x48, 0x83, 0xEC, 0x58, // sub rsp, 0x58
];

// Retail build tight-bubble Cascade 0 override (`call 0x002EE0F0` at +0x0098142E).
const CSM_TIGHT_C0_CALL_RVA: usize = 0x0098_142E;
const CSM_TIGHT_C0_STOCK: [u8; 5] = [0xE8, 0xBD, 0xCC, 0x96, 0xFF];
const CSM_TIGHT_C0_NOP: [u8; 5] = [0x31, 0xC0, 0x90, 0x90, 0x90];

// Retail build local-shadow (`CParaboloidShadow`) resolution table (.rdata) read by
// `ComputeLocalShadowRes` (+0x05ED7BD0): `[low=384, medium=512, high=512, ultra=1024]`.
const LOCAL_RES_TABLE_RVA: usize = 0x063D_EF88;
const LOCAL_RES_TABLE_STOCK: [u8; 16] = [
    0x80, 0x01, 0x00, 0x00, // low    = 384
    0x00, 0x02, 0x00, 0x00, // medium = 512
    0x00, 0x02, 0x00, 0x00, // high   = 512
    0x00, 0x04, 0x00, 0x00, // ultra  = 1024
];

// Retail build `ComputeBubbleSphere(out_sphere: *mut [f32; 4], arg1: f32, arg2: f32) -> u8`
// (+0x002EE0F0) and its keep-alive distance ratio global (`0x0849C024`, stock `2.25f`).
const LOCAL_BUBBLE_SPHERE_RVA: usize = 0x002E_E0F0;
const LOCAL_BUBBLE_SPHERE_ENTRY: [u8; 10] = [
    0x56, // push rsi
    0x57, // push rdi
    0x53, // push rbx
    0x48, 0x81, 0xEC, 0xE0, 0x00, 0x00, 0x00, // sub rsp, 0xE0
];
const LOCAL_BUBBLE_RATIO_GLOBAL_RVA: usize = 0x0849_C024;

// Retail build local-shadow Tier 3 -> Tier 2 demotion (`cmovne ecx, edx` at +0x01519270).
const LOCAL_NO_DEMOTE_RVA: usize = 0x0151_9270;
const LOCAL_NO_DEMOTE_STOCK: [u8; 3] = [0x0F, 0x45, 0xCA];
const LOCAL_NO_DEMOTE_NOP: [u8; 3] = [0x90, 0x90, 0x90];

// Retail build `ComputeLocalShadowTier(reserved: u32, score: f32, flags: u32, force: u8) -> u8`
// (+0x00117AB0).
const LOCAL_TIER_RVA: usize = 0x0011_7AB0;
const LOCAL_TIER_ENTRY: [u8; 10] = [
    0x41, 0x56, // push r14
    0x56, // push rsi
    0x57, // push rdi
    0x55, // push rbp
    0x53, // push rbx
    0x48, 0x83, 0xEC, 0x30, // sub rsp, 0x30
];

static CSM_BASE: AtomicUsize = AtomicUsize::new(0);
static CSM_PSSM_ORIG: AtomicUsize = AtomicUsize::new(0);
static CSM_LAMBDA_BITS: AtomicU32 = AtomicU32::new(0);
static CSM_LAST_STOCK_LAMBDA: AtomicU32 = AtomicU32::new(u32::MAX);
static CSM_LAST_ACTIVE_LAMBDA: AtomicU32 = AtomicU32::new(u32::MAX);
static CSM_LAST_C0_HALF_M: AtomicU32 = AtomicU32::new(u32::MAX);
static CSM_LOG_COUNT: AtomicU32 = AtomicU32::new(0);
static CSM_HALFRES_ORIG: AtomicUsize = AtomicUsize::new(0);
static CSM_HALFRES_BLOCKED: AtomicU64 = AtomicU64::new(0);
static LOCAL_TIER_ORIG: AtomicUsize = AtomicUsize::new(0);
static LOCAL_TIER_BOOST_BITS: AtomicU32 = AtomicU32::new(0);
static LOCAL_TIER_BOOSTED: AtomicU64 = AtomicU64::new(0);
static LOCAL_BUBBLE_SPHERE_ORIG: AtomicUsize = AtomicUsize::new(0);
static LOCAL_BUBBLE_SCALE_BITS: AtomicU32 = AtomicU32::new(0);
static LOCAL_BUBBLE_LAST_SCALE_BITS: AtomicU32 = AtomicU32::new(u32::MAX);

#[derive(Debug, Default, PartialEq)]
struct Plan {
    csm_res: Option<u32>,
    csm_lambda: Option<f32>,
    no_halfres: bool,
    full_frustum: bool,
    local_res: Option<u32>,
    local_no_demote: bool,
    local_tier_boost: Option<f32>,
    local_bubble_scale: Option<f32>,
}

impl Plan {
    fn from_env<F: Fn(&str) -> Option<String>>(get: F) -> Self {
        let preset = parse_bool(get("VCRR_SHADOW_FIX").as_deref()).unwrap_or(false);
        Self {
            csm_res: resolve_opt(get("VCRR_CSM_RES").as_deref(), parse_csm_res, preset.then_some(3072)),
            csm_lambda: resolve_opt(get("VCRR_CSM_LAMBDA").as_deref(), parse_csm_lambda, preset.then_some(0.78)),
            no_halfres: parse_bool(get("VCRR_CSM_NO_HALFRES").as_deref()).unwrap_or(preset),
            full_frustum: parse_bool(get("VCRR_CSM_FULL_FRUSTUM").as_deref()).unwrap_or(preset),
            local_res: resolve_opt(get("VCRR_LOCAL_RES").as_deref(), parse_local_shadow_res, preset.then_some(1024)),
            local_no_demote: parse_bool(get("VCRR_LOCAL_NO_DEMOTE").as_deref()).unwrap_or(preset),
            local_tier_boost: resolve_opt(get("VCRR_LOCAL_TIER_BOOST").as_deref(), parse_local_tier_boost, preset.then_some(2.5)),
            local_bubble_scale: resolve_opt(get("VCRR_LOCAL_BUBBLE_SCALE").as_deref(), parse_local_bubble_scale, preset.then_some(2.50)),
        }
    }

    fn is_empty(&self) -> bool {
        self.csm_res.is_none()
            && self.csm_lambda.is_none()
            && !self.no_halfres
            && !self.full_frustum
            && self.local_res.is_none()
            && !self.local_no_demote
            && self.local_tier_boost.is_none()
            && self.local_bubble_scale.is_none()
    }
}

fn is_off_token(trimmed: &str) -> bool {
    matches!(trimmed.to_ascii_lowercase().as_str(), "0" | "off" | "stock" | "false" | "no")
}

fn resolve_opt<T, P: Fn(Option<&str>) -> Option<T>>(raw: Option<&str>, parse: P, default: Option<T>) -> Option<T> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => default,
        Some(trimmed) if is_off_token(trimmed) => None,
        Some(trimmed) => parse(Some(trimmed)).or(default),
    }
}

fn parse_bool(value: Option<&str>) -> Option<bool> {
    let trimmed = value?.trim();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "stock" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn parse_csm_res(value: Option<&str>) -> Option<u32> {
    let trimmed = value?.trim();
    if trimmed.is_empty() || is_off_token(trimmed) {
        return None;
    }
    match trimmed.parse::<u32>() {
        Ok(res) if (1024..=4096).contains(&res) && res.is_multiple_of(256) => Some(res),
        _ => {
            tracing::warn!("VCRR_CSM_RES={trimmed}: expected a multiple of 256 in 1024..=4096 (e.g. 2560 or 3072); keeping default");
            None
        }
    }
}

fn parse_local_shadow_res(value: Option<&str>) -> Option<u32> {
    let trimmed = value?.trim();
    if trimmed.is_empty() || is_off_token(trimmed) {
        return None;
    }
    match trimmed.parse::<u32>() {
        Ok(res) if (256..=1024).contains(&res) && res.is_multiple_of(128) => Some(res),
        _ => {
            tracing::warn!("VCRR_LOCAL_RES={trimmed}: expected a multiple of 128 in 256..=1024 (e.g. 512, 768, or 1024); keeping default");
            None
        }
    }
}

fn parse_local_bubble_scale(value: Option<&str>) -> Option<f32> {
    let trimmed = value?.trim();
    if trimmed.is_empty() || is_off_token(trimmed) {
        return None;
    }
    match trimmed.parse::<f32>() {
        Ok(scale) if scale.is_finite() && (1.0..=6.0).contains(&scale) => Some(scale),
        _ => {
            tracing::warn!("VCRR_LOCAL_BUBBLE_SCALE={trimmed}: expected a float in 1.0..=6.0 (e.g. 2.5); keeping default");
            None
        }
    }
}

fn parse_local_tier_boost(value: Option<&str>) -> Option<f32> {
    let trimmed = value?.trim();
    if trimmed.is_empty() || is_off_token(trimmed) {
        return None;
    }
    match trimmed.parse::<f32>() {
        Ok(boost) if boost.is_finite() && (1.0..=10.0).contains(&boost) => Some(boost),
        _ => {
            tracing::warn!("VCRR_LOCAL_TIER_BOOST={trimmed}: expected a float in 1.0..=10.0 (e.g. 2.5); keeping default");
            None
        }
    }
}

fn parse_csm_lambda(value: Option<&str>) -> Option<f32> {
    let trimmed = value?.trim();
    if trimmed.is_empty() || is_off_token(trimmed) {
        return None;
    }
    match trimmed.parse::<f32>() {
        Ok(lambda) if lambda.is_finite() && (0.10..=0.99).contains(&lambda) => Some(lambda),
        _ => {
            tracing::warn!("VCRR_CSM_LAMBDA={trimmed}: expected a float in 0.10..=0.99 (stock is 0.90, e.g. 0.78); keeping default");
            None
        }
    }
}

extern "system" fn csm_no_halfres_detour(mgr: *const c_void) -> u8 {
    type Original = extern "system" fn(*const c_void) -> u8;
    // SAFETY: `install` stored the trampoline with this exact Win64 ABI (`rcx -> al`).
    let original: Original = unsafe { std::mem::transmute(CSM_HALFRES_ORIG.load(Ordering::Acquire)) };
    let stock = original(mgr);
    if stock != 0 {
        let count = CSM_HALFRES_BLOCKED.fetch_add(1, Ordering::Relaxed) + 1;
        if count == 1 || count == 60 || count.is_multiple_of(600) {
            tracing::info!(
                blocked_frames = count,
                "csm_tuning: blocked dynamic half-res CSM shadow fallback (0x03282450)"
            );
        }
    }
    0
}

extern "system" fn local_bubble_sphere_detour(out_sphere: *mut [f32; 4], arg1: f32, arg2: f32) -> u8 {
    type Original = extern "system" fn(*mut [f32; 4], f32, f32) -> u8;
    // SAFETY: `install` stored the trampoline with this exact Win64 ABI (`rcx, xmm1, xmm2 -> al`).
    let original: Original = unsafe { std::mem::transmute(LOCAL_BUBBLE_SPHERE_ORIG.load(Ordering::Acquire)) };
    let ok = original(out_sphere, arg1, arg2);
    if ok != 0 && !out_sphere.is_null() {
        let scale = f32::from_bits(LOCAL_BUBBLE_SCALE_BITS.load(Ordering::Relaxed));
        let effective = if scale > 1.0 && scale.is_finite() { scale } else { 1.0 };
        let prev_bits = LOCAL_BUBBLE_LAST_SCALE_BITS.swap(effective.to_bits(), Ordering::Relaxed);
        let base = CSM_BASE.load(Ordering::Acquire);
        if prev_bits != effective.to_bits() && base != 0 {
            let ratio = 2.25f32 * effective;
            // SAFETY: `0x0849C024` is the title's writable `.bss` keep-alive ratio float.
            unsafe {
                std::ptr::write_unaligned((base + LOCAL_BUBBLE_RATIO_GLOBAL_RVA) as *mut f32, ratio);
            }
        }
        // SAFETY: `out_sphere` is the title's live 16-byte aligned sphere `(x, y, z, radius)`.
        let sphere = unsafe { &mut *out_sphere };
        let stock_r = sphere[3];
        if effective > 1.0 && stock_r > 0.0 && stock_r.is_finite() {
            sphere[3] = stock_r * effective;
        }
        if prev_bits != effective.to_bits() && stock_r > 0.0 && stock_r.is_finite() {
            tracing::info!(
                stock_radius = stock_r,
                scaled_radius = sphere[3],
                scale = effective,
                ratio = 2.25f32 * effective,
                "csm_tuning: local shadow bubble sphere radius updated (0x002EE0F0)"
            );
        }
    }
    ok
}

extern "system" fn local_tier_boost_detour(reserved: u32, score: f32, flags: u32, force: u8) -> u8 {
    type Original = extern "system" fn(u32, f32, u32, u8) -> u8;
    // SAFETY: `install` stored the trampoline with this exact Win64 ABI (`ecx, xmm1, r8d, r9b -> al`).
    let original: Original = unsafe { std::mem::transmute(LOCAL_TIER_ORIG.load(Ordering::Acquire)) };
    let boost = f32::from_bits(LOCAL_TIER_BOOST_BITS.load(Ordering::Relaxed));
    let boosted = if score > 0.0 { score * boost } else { score };
    let tier = original(reserved, boosted, flags, force);
    if score > 0.0 && score <= 0.75 && boosted > 0.75 && tier == 3 {
        let count = LOCAL_TIER_BOOSTED.fetch_add(1, Ordering::Relaxed) + 1;
        if count == 1 || count == 120 || count.is_multiple_of(3600) {
            tracing::info!(
                boosted_lights = count,
                stock_score = score,
                boosted_score = boosted,
                "csm_tuning: promoted local shadow light to Tier 3 (0x00117AB0)"
            );
        }
    }
    tier
}

extern "system" fn csm_pssm_detour(stock_lambda: f32) {
    type Original = extern "system" fn(f32);
    // SAFETY: `install` stored the trampoline with this exact Win64 ABI (`xmm0: f32 -> void`).
    let original: Original = unsafe { std::mem::transmute(CSM_PSSM_ORIG.load(Ordering::Acquire)) };
    let target = f32::from_bits(CSM_LAMBDA_BITS.load(Ordering::Relaxed));
    let active_lambda = if stock_lambda > 0.0 && (0.10..=0.99).contains(&target) {
        target
    } else {
        stock_lambda
    };
    original(active_lambda);
    let base = CSM_BASE.load(Ordering::Acquire);
    if base != 0 {
        // SAFETY: `CSM_SPLITS_RVA` holds the five live `f32` cascade splits written by `original`.
        let splits: [f32; 5] = unsafe { std::ptr::read_unaligned((base + CSM_SPLITS_RVA) as *const [f32; 5]) };
        let c0_bucket = (splits[1].max(0.0) * 2.0) as u32;
        let prev_lambda = CSM_LAST_STOCK_LAMBDA.swap(stock_lambda.to_bits(), Ordering::Relaxed);
        let prev_active = CSM_LAST_ACTIVE_LAMBDA.swap(active_lambda.to_bits(), Ordering::Relaxed);
        let prev_c0 = CSM_LAST_C0_HALF_M.swap(c0_bucket, Ordering::Relaxed);
        if (prev_lambda != stock_lambda.to_bits()
            || prev_active != active_lambda.to_bits()
            || prev_c0 != c0_bucket)
            && CSM_LOG_COUNT.fetch_add(1, Ordering::Relaxed) < 64
        {
            tracing::info!(
                stock_lambda,
                active_lambda,
                near = splits[0],
                c0 = splits[1],
                c1 = splits[2],
                c2 = splits[3],
                c3 = splits[4],
                "csm_tuning: CSM cascade splits updated"
            );
        }
    }
}

/// Applies opt-in sun (CSM) and nighttime local-light shadow tuning before the title starts.
pub(super) fn install(blake3_hex: &str, base: usize) {
    if blake3_hex != RETAIL_BUILD {
        return;
    }
    let plan = Plan::from_env(|k| {
        std::env::var(k).ok().or_else(|| {
            (k == "VCRR_SHADOW_FIX" && crate::settings::shadow_fix()).then(|| "1".to_owned())
        })
    });
    if plan.is_empty() {
        return;
    }
    CSM_BASE.store(base, Ordering::Release);

    if let Some(res) = plan.csm_res {
        let mut patched = CSM_RES_TABLE_STOCK;
        patched[8..12].copy_from_slice(&res.to_le_bytes());
        // SAFETY: verified 16-byte `.rdata` table on `RETAIL_BUILD`, before title start.
        match unsafe { vcrr_loader::patch(base + CSM_RES_TABLE_RVA, &CSM_RES_TABLE_STOCK, &patched) } {
            Ok(()) => tracing::info!("csm_tuning: CSM high resolution patched: 2048 -> {res} ({res}x{})", res * 4),
            Err(error) => tracing::warn!(%error, "csm_tuning: could not patch CSM resolution table"),
        }
    }

    if let Some(lambda) = plan.csm_lambda {
        CSM_LAMBDA_BITS.store(lambda.to_bits(), Ordering::Release);
        // SAFETY: verified 12-byte prologue at `+0x00CC1690` with no RIP-relative operands.
        match unsafe {
            vcrr_loader::detour(
                base + CSM_PSSM_RVA,
                &CSM_PSSM_ENTRY,
                &[],
                csm_pssm_detour as *const () as usize,
                &CSM_PSSM_ORIG,
            )
        } {
            Ok(()) => tracing::info!(lambda, "csm_tuning: CSM PSSM lambda detour installed (0x00CC1690)"),
            Err(error) => tracing::warn!(%error, "csm_tuning: could not install CSM PSSM lambda detour"),
        }
    }

    if plan.no_halfres {
        // SAFETY: verified 6-byte prologue at `+0x03282450` with no RIP-relative operands.
        match unsafe {
            vcrr_loader::detour(
                base + CSM_HALFRES_RVA,
                &CSM_HALFRES_ENTRY,
                &[],
                csm_no_halfres_detour as *const () as usize,
                &CSM_HALFRES_ORIG,
            )
        } {
            Ok(()) => tracing::info!("csm_tuning: CSM dynamic half-res fallback disabled (0x03282450)"),
            Err(error) => tracing::warn!(%error, "csm_tuning: could not install CSM no-halfres detour"),
        }
    }

    if plan.full_frustum {
        // SAFETY: verified 5-byte `call 0x002EE0F0` at `+0x0098142E`.
        match unsafe { vcrr_loader::patch(base + CSM_TIGHT_C0_CALL_RVA, &CSM_TIGHT_C0_STOCK, &CSM_TIGHT_C0_NOP) } {
            Ok(()) => tracing::info!("csm_tuning: CSM Cascade 0 tight-bubble shrink disabled (full-frustum C0)"),
            Err(error) => tracing::warn!(%error, "csm_tuning: could not patch CSM Cascade 0 tight-bubble call"),
        }
    }

    if plan.local_no_demote {
        // SAFETY: verified 3-byte `cmovne ecx, edx` at `+0x01519270`.
        match unsafe { vcrr_loader::patch(base + LOCAL_NO_DEMOTE_RVA, &LOCAL_NO_DEMOTE_STOCK, &LOCAL_NO_DEMOTE_NOP) } {
            Ok(()) => tracing::info!("csm_tuning: local shadow Tier 3 -> Tier 2 bubble demotion disabled (0x01519270)"),
            Err(error) => tracing::warn!(%error, "csm_tuning: could not patch local shadow Tier 3 demotion"),
        }
    }

    if let Some(boost) = plan.local_tier_boost {
        LOCAL_TIER_BOOST_BITS.store(boost.to_bits(), Ordering::Release);
        // SAFETY: verified 10-byte prologue at `+0x00117AB0` with no RIP-relative operands.
        match unsafe {
            vcrr_loader::detour(
                base + LOCAL_TIER_RVA,
                &LOCAL_TIER_ENTRY,
                &[],
                local_tier_boost_detour as *const () as usize,
                &LOCAL_TIER_ORIG,
            )
        } {
            Ok(()) => tracing::info!(boost, "csm_tuning: local shadow tier boost installed (0x00117AB0)"),
            Err(error) => tracing::warn!(%error, "csm_tuning: could not install local shadow tier boost detour"),
        }
    }

    if let Some(scale) = plan.local_bubble_scale {
        LOCAL_BUBBLE_SCALE_BITS.store(scale.to_bits(), Ordering::Release);
        // SAFETY: verified 10-byte prologue at `+0x002EE0F0` with no RIP-relative operands.
        match unsafe {
            vcrr_loader::detour(
                base + LOCAL_BUBBLE_SPHERE_RVA,
                &LOCAL_BUBBLE_SPHERE_ENTRY,
                &[],
                local_bubble_sphere_detour as *const () as usize,
                &LOCAL_BUBBLE_SPHERE_ORIG,
            )
        } {
            Ok(()) => tracing::info!(scale, "csm_tuning: local shadow bubble sphere detour installed (0x002EE0F0)"),
            Err(error) => tracing::warn!(%error, "csm_tuning: could not install local shadow bubble scale detour"),
        }
    }

    if let Some(lres) = plan.local_res {
        let mut patched = LOCAL_RES_TABLE_STOCK;
        patched[4..8].copy_from_slice(&lres.to_le_bytes());
        patched[8..12].copy_from_slice(&lres.to_le_bytes());
        // SAFETY: verified 16-byte `.rdata` table at `+0x063DEF88`, before title start.
        match unsafe { vcrr_loader::patch(base + LOCAL_RES_TABLE_RVA, &LOCAL_RES_TABLE_STOCK, &patched) } {
            Ok(()) => tracing::info!(
                "csm_tuning: local shadow medium/high base resolution patched: 512 -> {lres} (tiers: {}/{lres}/{}/{})",
                lres * 2,
                lres / 2,
                lres / 4
            ),
            Err(error) => tracing::warn!(%error, "csm_tuning: could not patch local shadow resolution table"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_parsers_validate_bounds() {
        assert_eq!(parse_csm_res(None), None);
        assert_eq!(parse_csm_res(Some("off")), None);
        assert_eq!(parse_csm_res(Some("2560")), Some(2560));
        assert_eq!(parse_csm_res(Some("3072")), Some(3072));
        assert_eq!(parse_csm_res(Some("3000")), None);
        assert_eq!(parse_csm_res(Some("8192")), None);

        assert_eq!(parse_local_shadow_res(None), None);
        assert_eq!(parse_local_shadow_res(Some("off")), None);
        assert_eq!(parse_local_shadow_res(Some("512")), Some(512));
        assert_eq!(parse_local_shadow_res(Some("768")), Some(768));
        assert_eq!(parse_local_shadow_res(Some("1024")), Some(1024));
        assert_eq!(parse_local_shadow_res(Some("600")), None);
        assert_eq!(parse_local_shadow_res(Some("2048")), None);

        assert_eq!(parse_local_tier_boost(None), None);
        assert_eq!(parse_local_tier_boost(Some("off")), None);
        assert_eq!(parse_local_tier_boost(Some("2.5")), Some(2.5));
        assert_eq!(parse_local_tier_boost(Some("0.5")), None);
        assert_eq!(parse_local_tier_boost(Some("20.0")), None);

        assert_eq!(parse_csm_lambda(None), None);
        assert_eq!(parse_csm_lambda(Some("stock")), None);
        assert_eq!(parse_csm_lambda(Some("0.78")), Some(0.78));
        assert_eq!(parse_csm_lambda(Some("0.01")), None);
        assert_eq!(parse_csm_lambda(Some("1.20")), None);
    }

    #[test]
    fn preset_off_stays_empty_and_preset_on_allows_per_knob_overrides() {
        let empty = Plan::from_env(|_| None);
        assert!(empty.is_empty());

        let preset = Plan::from_env(|k| (k == "VCRR_SHADOW_FIX").then(|| "1".to_owned()));
        assert_eq!(
            preset,
            Plan {
                csm_res: Some(3072),
                csm_lambda: Some(0.78),
                no_halfres: true,
                full_frustum: true,
                local_res: Some(1024),
                local_no_demote: true,
                local_tier_boost: Some(2.5),
                local_bubble_scale: Some(2.50),
            }
        );

        let overridden = Plan::from_env(|k| match k {
            "VCRR_SHADOW_FIX" => Some("1".to_owned()),
            "VCRR_CSM_RES" => Some("2560".to_owned()),
            "VCRR_LOCAL_RES" => Some("off".to_owned()),
            "VCRR_CSM_FULL_FRUSTUM" => Some("0".to_owned()),
            _ => None,
        });
        assert_eq!(overridden.csm_res, Some(2560));
        assert_eq!(overridden.local_res, None);
        assert!(!overridden.full_frustum);
        assert!(overridden.no_halfres);
    }
}
