//! Raw reflections for Ray Reconstruction: which of the title's programs they change, and
//! the host's word on them, given before the first translation. Off (the default, and
//! wherever Ray Reconstruction does not run from the start), every program translates as
//! before and keeps its cache entry.

#![allow(dead_code)]

use super::lower;

/// Reflection ray budget cull pass (`03e3e26783a5799b`), dispatched once per layer with the
/// layer in s6: 0 opaque, 1 glass, 2 water. With the raw reflections, the host supplies per-layer
/// 2x2 block sub-sampling counts (`1..=4`, 0 = stock title budget) via `USER_REFLECTION_FRAME`
/// dword [`REFLECTION_KEEP_MASK`].
pub(crate) const RAY_BUDGET_CULL: [u8; 16] = [
    0x46, 0x5a, 0x92, 0x75, 0xaf, 0x3b, 0xb2, 0xb2, 0xd1, 0x75, 0x0b, 0xf4, 0x5f, 0x96, 0x21, 0xa6,
];

/// `USER_REFLECTION_FRAME` dword holding per-layer full-grid sub-sampling codes (`0` stock,
/// `1..=4` fixed 2x2 S_4, `5` adaptive 1/16..1/4, `6` adaptive 1/8..1/2, `7` adaptive 1/4..1.00):
/// bits 0..=2 opaque (`layer == 0`), bits 4..=6 glass (`layer == 1`), bits 8..=10 water (`layer == 2`).
pub const REFLECTION_KEEP_MASK: u32 = 1;

/// Where the opaque ray pre-pass and its screen-space variant form the sample-table texel and read
/// the title's frame counter (constant byte 0x180).
#[derive(Clone, Copy)]
pub(crate) struct SampleCycle {
    pub table: usize,
    pub frame_read: usize,
    pub frame_sgpr: u8,
}

/// The host's word on the raw reflections ([`set_rr_raw`]); off until it is given.
static RR_RAW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The host's word on the raw reflections, given before the first translation: on only where
/// Ray Reconstruction runs from the start and every title site was patched as expected.
pub fn set_rr_raw(on: bool) {
    RR_RAW.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Raw reflections for Ray Reconstruction (the host's word, [`set_rr_raw`]): the title's
/// reflection filters are off, its reflection programs trace on the full grid with their own
/// ray numbers and store each pixel's own sample, and Ray Reconstruction denoises them. Only
/// those programs ([`raw_program`]) are translated otherwise.
pub fn rr_raw() -> bool {
    #[cfg(test)]
    if let Some(on) = FORCED.get() {
        return on;
    }
    RR_RAW.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(test)]
thread_local! {
    static FORCED: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` with the raw reflections forced on or off on this thread, in tests.
#[cfg(test)]
pub(crate) fn with_rr_raw<R>(on: bool, f: impl FnOnce() -> R) -> R {
    crate::with_translation_setting(&FORCED, Some(on), f)
}

/// The containers, besides the reflection programs named here, whose stores of a packed word
/// the raw reflections change (`lower.rs` `packed_word`).
const PACKED_WORDS: &[[u8; 16]] = &[
    hex16(0x01a7dd0721ee98e92a28c0d4ecd7a334),
    hex16(0x037ffeb9296433624e15789cfc028de2),
    hex16(0x0668887ebb04410aef917ef3ba33fc04),
    hex16(0x07e97136926db61762e33a7fc7800394),
    hex16(0x08f974769efe44e20c990338d09fb2a7),
    hex16(0x096aadd75ed19e5e73a86c059ae920b3),
    hex16(0x0bd2422c36a7f49aeb5431e75809be59),
    hex16(0x0d9811418ea66c88af8729d1041504f8),
    hex16(0x0ec392cd8a83f758a25a3c1470b14506),
    hex16(0x0f0bb9cc69b35582130d54977364aab4),
    hex16(0x0f42d8e0b8e9dbaab6b0aa7c332dc992),
    hex16(0x11bc9eb74dd9e72cba91a4701fd2de91),
    hex16(0x1226dd445b5f52ddc2ad8769278c3184),
    hex16(0x17936e0ee07505682d9fada7787d0b0b),
    hex16(0x189706aae8c113b8613c5ee20c427420),
    hex16(0x18aa94dfcc5910a481cd99cecdb8094b),
    hex16(0x18dd106f62d3d78296028eb2ed0d2446),
    hex16(0x193e6b5be3bb0bc01ab8bb2e72ec7bb0),
    hex16(0x1b0e5892c8b40bba0617e86616145f09),
    hex16(0x1b4372577768fb5aad901a36d176352e),
    hex16(0x1f4597795b568350fd473b584420a5d9),
    hex16(0x1fee305a1eeb41d1bc529eb59600492b),
    hex16(0x2691f27cd31ffee867f450dcd9d12b1e),
    hex16(0x26c904b32c575fb45ca78956b04ed9ca),
    hex16(0x2ad7470b13cdd9d426de18e44f44b268),
    hex16(0x2adc72bc50cdfc044ce7da4b0cf22c30),
    hex16(0x2b0e7e48c95b73f6783a261cb172ba92),
    hex16(0x2b53ca687fa9a5e868fc6003627bc60e),
    hex16(0x2ca7bbf74a8add1832f772f882e39571),
    hex16(0x2e059cb34e54d20a8c48789c986fc024),
    hex16(0x307c85a98da880f25de6f5210506df05),
    hex16(0x35c625366c3797cadaf38fcb34a64f96),
    hex16(0x35f0b9f020915f2e0f8003cc0bbbc68d),
    hex16(0x379a902750ac796bfb0ff6d4c8ce4db5),
    hex16(0x37ee84034848086400e6ff606b256048),
    hex16(0x39f4c2a21a3053fd81148d27c1d3e95d),
    hex16(0x3b78b49629866cbd3f648be8c6bc104e),
    hex16(0x3d3cf5bfbddc0a2ee3817734755cd0be),
    hex16(0x3f56d00b68f025479703629ad9eb4f1e),
    hex16(0x43b8fad2fa1951de4c9f17833cabb8ab),
    hex16(0x44d0765de209d0767fe483b2948bcddd),
    hex16(0x4760171541e027a3741102a478b9ca3e),
    hex16(0x4791687e3a14d4cfaa7fa167cfcf4213),
    hex16(0x49939faa2899e322ce94a9941c9dd822),
    hex16(0x4a5bbe53b486269f22069712ad5299d8),
    hex16(0x4c8e6b60bd8af9efed3a63f27855cfc4),
    hex16(0x4ea38322328b3470cb43fe6ee4adb9df),
    hex16(0x581dab2cd8bcf22e5c964b98e90348d1),
    hex16(0x5983aac11d17f66e1fcd30207c52f522),
    hex16(0x5a1d0c0069d702692326084fc5937a54),
    hex16(0x60f65a0739c06c35e7c51c8855d32c22),
    hex16(0x61817dce4fa7f8fa8e16633c4f3b605c),
    hex16(0x6216180a747fc1ee5a78725f1c100df9),
    hex16(0x634c4178fcf1f612650cc813e049ccec),
    hex16(0x63a4059ada9366a3f238a7c793483e56),
    hex16(0x6497e1581ce50123b860aae7c8ba3afd),
    hex16(0x68876cd9fcd569848024da3126a3625c),
    hex16(0x6c8523d5767852e0cf856d3a859772b8),
    hex16(0x6d23364622418869dac8dae919206fde),
    hex16(0x6d393f01c84304589f80d9016b0818a1),
    hex16(0x6d42a9d8be32337386daafd0695563f1),
    hex16(0x6e87de15f83da7f6922abad0bb32f98c),
    hex16(0x6f6e175b0cb2b9e68813fdb1f25e393d),
    hex16(0x7238682add311c58616778846e9c9330),
    hex16(0x72620bc81caddeb38df9319cddcbd29d),
    hex16(0x751492cab00e6ba087d7370906edf20a),
    hex16(0x77214f3b48003ff71cd87e1db9834e97),
    hex16(0x778382c7ea6d0871435ffae588954d71),
    hex16(0x79c4fc6d8f0b7fb42720aa4ae9dc5948),
    hex16(0x7b523821b80616110b9c4fb87f30359e),
    hex16(0x7ccbdae06eb26d2d9c8e6f64318dcde0),
    hex16(0x7dfe470d5930cf3d0155d46d71d57ca0),
    hex16(0x7e4f66c8ed69701c0abbe497e7430a24),
    hex16(0x7e9f4d75149c5673624656daa620e24b),
    hex16(0x7fbe6e1dfe06a3a5f555fe8fc09ac543),
    hex16(0x81ae77762ee0aa3b042a57baa82471cb),
    hex16(0x823bfb65ac82ba8fb08d3e565ff3f57e),
    hex16(0x832ada816e750b0c42651c6ca58ee53c),
    hex16(0x846fb6fb5fa1e2c9d3093c70d1b87b38),
    hex16(0x84a3d658f538209c88927b78f669bddb),
    hex16(0x84c0303ab45edb5d7b6e1a1f0f7eb723),
    hex16(0x8775a41c70b50c9dced67073598fdaa5),
    hex16(0x87e6a65cc86e8ed892deadb5389ad6c4),
    hex16(0x89db99696fc99a870da2b1c2491463d5),
    hex16(0x8a0993d9633a79cd8a3ad9d6f814418a),
    hex16(0x8ae3bd4c8b38bb7bb6dd1b927bbdc150),
    hex16(0x8f62b5d5ce6bdc23820c428396d2fd61),
    hex16(0x902673c2efa2292c045ccf3e384cbf06),
    hex16(0x92328756091f4dd762494dc07e8d80ac),
    hex16(0x943c7921e7e9b657eb4d5496dc439b2f),
    hex16(0x9b253fec8c43d13f858ccfcfe39351b5),
    hex16(0x9b9acf7b2737c2b347a89481367697e0),
    hex16(0x9be72d980711156c55eb36b985c65800),
    hex16(0x9dd5b69273710bd8f0f65c96d3b9e886),
    hex16(0x9ee0d6f8fd87f7de5b7823ff4eac8989),
    hex16(0xa0794f7fe808a42411457980fb3d1549),
    hex16(0xa2219fa058136675393acfad5f5b6626),
    hex16(0xa343a5c784676b516ac5719862b090fc),
    hex16(0xa3a16507cea80f59e09a7e594d4cbdcb),
    hex16(0xa3ab37da548ffa811c937735c8fe8058),
    hex16(0xa3d7a44a0e12b4cbeeb416038dd88011),
    hex16(0xa3f69c7754192c888a7498b97285f0a8),
    hex16(0xa62d11a6bef57571a1ab8e73e10c470b),
    hex16(0xabdf35fa81019d378f0e1e7474b11abb),
    hex16(0xb0e8dc468c126be7fb590f9351e1eeea),
    hex16(0xb27da87db232496b9d9465529562a1c8),
    hex16(0xb510f3a238594f7d006ffe785f3dcd5d),
    hex16(0xb59a6090a677e23d9bad0c4eb89e56a7),
    hex16(0xb869670766fae914b3f6dc75388a9da9),
    hex16(0xba0115a0af29fb53c2b85a7c0492230e),
    hex16(0xbb4e91dcd9a2b6b5c30351e426965a55),
    hex16(0xbb600289cbf42b0a5e98cd9cbeb14044),
    hex16(0xbbb12270190f4bdefebd9347e44a10b8),
    hex16(0xbe8c509ecfd5cd57916dafb77f36b61d),
    hex16(0xbfdc6b30b7e4d725d286f9d71a69da02),
    hex16(0xc03eff8906e3e545fb894f4be45491c2),
    hex16(0xc0ee8bb4d668e7fe4c549cde30e36fcc),
    hex16(0xc35d636fe3b6724f3a527917e348ddd9),
    hex16(0xc7857b08181f12876a820b87ca7e07a0),
    hex16(0xc9ba3fca4be44945f4e11152311c0059),
    hex16(0xca02720296c106585ffa2469738171ac),
    hex16(0xcba79ed7e1b4e5273fa4895a502cef0a),
    hex16(0xcc687e79d4295b6b4c268cbf354c1a01),
    hex16(0xcdbeec94723fcd7ae005918501ad65db),
    hex16(0xcf641f468ce0ff7611bd01aac2c2c1ef),
    hex16(0xd244f10156865f956c257fca26245953),
    hex16(0xd849fef74da11cee5c49a2c93df69a87),
    hex16(0xddbf5bcdd3270c060378eca4464ee920),
    hex16(0xde0fbc9e7a07872a9e2124249694a66c),
    hex16(0xe0de242a972d053939a34f1326e651b6),
    hex16(0xe250dbbd6bffde8971cd431a1dce7e61),
    hex16(0xe31db7cdb04110ddc674fd0ced8e18ae),
    hex16(0xe62c742141f08a759eb5602bca558f9c),
    hex16(0xe64945548af684d9bbc819472271d5f7),
    hex16(0xe7611b7d9e89f746039e20b4153337a8),
    hex16(0xea50229b101aef68063beb09a306795b),
    hex16(0xead53d2b9c04a91a11bed4b81d8aa447),
    hex16(0xeda26e7bfc1b045a8b54a833e249988a),
    hex16(0xedc0687eb5bed2f582c7901828521c44),
    hex16(0xee48bcb1aac85b7a51a61c237a4e104b),
    hex16(0xee4b3370e5d2bc1956a1eeb15421ebbf),
    hex16(0xf3dcf7e91e7616fd97061c4e3d111b34),
    hex16(0xf45c301e3959f7fd5dbc259d94563846),
    hex16(0xf4a86cadf07ef78eabcce857df1029c2),
    hex16(0xf745b356c2fb67429159a44475f975f5),
    hex16(0xf75c3d454a44e1f94debb9a70ca62527),
    hex16(0xf859d239ed43aacaae0042af3a1ef52b),
    hex16(0xf9c069718748f8a59a7e29dd18baa88e),
    hex16(0xf9c325e86dd8192d38be48c87b098062),
    hex16(0xfbfc443138db0469e72313cfde077f7b),
    hex16(0xfcb9d30613f070d7a1301080d46c54f7),
    hex16(0xfcd232007a61d757b052632edd2bdebd),
    hex16(0xff325958a4135c8645dedc534e1c2f3c),
    hex16(0xff9aae55aa673097eb8c23a0dc145fe8),
];

/// A digest written as one number, its first byte the highest.
const fn hex16(v: u128) -> [u8; 16] {
    v.to_be_bytes()
}

/// Whether the raw reflections change the program of a container with this digest.
pub(crate) fn raw_program(digest: [u8; 16]) -> bool {
    rr_raw()
        && (digest == RAY_BUDGET_CULL
            || sample_cycle(digest).is_some()
            || ray_numbers(digest).is_some()
            || reflection_dither(digest)
            || lower::reflection_color::resolve(digest).is_some()
            || PACKED_WORDS.contains(&digest))
}

/// Whether the raw reflections change the translation of this container: its entry in a
/// cache of translations is then one of its own, and every other program keeps its entry.
pub fn raw_reflections_for(container: &[u8]) -> bool {
    rr_raw()
        && container.starts_with(b"DXBC")
        && container
            .get(4..20)
            .and_then(|d| <[u8; 16]>::try_from(d).ok())
            .is_some_and(raw_program)
}

/// Ray Reconstruction accumulates longer than the title's 8-frame reflection history, so with
/// the raw reflections each pixel's ray sample sequence has the 64-frame period of the frame counter.
pub(crate) fn sample_cycle(digest: [u8; 16]) -> Option<SampleCycle> {
    const OPAQUE: [u8; 16] = [0x33, 0xf4, 0xd8, 0x6f, 0x45, 0xf9, 0x18, 0x6a, 0xbc, 0x1f, 0xce, 0x2d, 0x84, 0x3c, 0x01, 0x8b];
    const OPAQUE_SSR: [u8; 16] = [0xad, 0x9b, 0x96, 0x01, 0xbb, 0x2b, 0x2a, 0x5e, 0x7a, 0x77, 0xfb, 0xdc, 0x6a, 0x44, 0x12, 0x60];
    if !rr_raw() {
        return None;
    }
    match digest {
        OPAQUE => Some(SampleCycle { table: 0x1930, frame_read: 0x19dc, frame_sgpr: 56 }),
        OPAQUE_SSR => Some(SampleCycle { table: 0x1980, frame_read: 0x1a3c, frame_sgpr: 64 }),
        _ => None,
    }
}

/// Offsets in the opaque ray pre-pass (`fd8393c7f4e0e3da`): `v_cvt_f32_ubyte1` of the table read
/// (phi; `ubyte0`, u1, follows at +4), the image load that reads the pixel in v[10:11], and the
/// try counter s15 of the GGX loop.
pub(crate) const RAY_NUMBERS_CVT: usize = 0x1ab8;
pub(crate) const RAY_NUMBERS_PIXEL: usize = 0x0328;
pub(crate) const RAY_NUMBERS_TRY: usize = 0x1a90;

/// `USER_REFLECTION_RESOLVE` dword of the extent of the water or alpha resolve (0: the opaque resolve's).
pub const WATER_RESOLVE_EXTENT: u32 = 16;

/// The prepass whose sample-table numbers are replaced by a per-pixel, per-frame hash.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RayPass {
    /// Opaque ray pre-pass (`fd8393c7f4e0e3da`), at [`RAY_NUMBERS_CVT`].
    Opaque,
    /// Water ray pre-pass (`049459e0c78e0d50`) and its screen-space variant (`11276d0c8bbe180a`):
    /// every `v_cvt_f32_ubyte0`/`ubyte1` of a `buffer_load_format_x` result, which only the GGX
    /// loop's table read is.
    Water,
}

pub(crate) fn ray_numbers(digest: [u8; 16]) -> Option<RayPass> {
    const WATER_SSR: [u8; 16] = [0x05, 0x88, 0xa5, 0x45, 0x32, 0x26, 0xb3, 0xbd, 0x8a, 0x99, 0xd2, 0x58, 0x65, 0x1f, 0xe7, 0x7f];
    const WATER: [u8; 16] = [0x73, 0x68, 0x2c, 0x7e, 0x5b, 0xb2, 0x57, 0x4b, 0x4e, 0xf8, 0xf1, 0xa0, 0x91, 0xcc, 0x47, 0x32];
    if !rr_raw() {
        return None;
    }
    match digest {
        WATER_SSR | WATER => Some(RayPass::Water),
        _ => {
            sample_cycle(digest).filter(|cycle| cycle.table == 0x1930)?;
            Some(RayPass::Opaque)
        }
    }
}

/// Material mask generation pass (`f0c91b4d2578f5bf`).
const MATERIAL_MASKS: [u8; 16] = [0xe0, 0x06, 0xfc, 0x6e, 0x5e, 0x9c, 0xd5, 0xed, 0x60, 0x11, 0x32, 0xd8, 0x1d, 0x76, 0xbf, 0xc2];

/// Offsets in the material mask pass of `v_cmp_gt_f32 vcc, term, noise`, one per material
/// branch: a pixel whose term is above the interleaved gradient noise gets stencil bit 2, and
/// the opaque ray pre-pass gives it no ray (the tiled reflection upscale fills it from neighbours).
pub(crate) const REFLECTION_DITHER_TESTS: [usize; 8] = [0x334c, 0x3408, 0x34b8, 0x3730, 0x37dc, 0x3a68, 0x3b14, 0x3bc4];

pub(crate) fn reflection_dither(digest: [u8; 16]) -> bool {
    digest == MATERIAL_MASKS && rr_raw()
}


#[cfg(test)]
mod tests {
    use super::*;

    fn container(digest: [u8; 16]) -> Vec<u8> {
        let mut c = b"DXBC".to_vec();
        c.extend_from_slice(&digest);
        c
    }

    #[test]
    fn off_changes_no_program_and_no_cache_entry() {
        with_rr_raw(false, || {
            for digest in [RAY_BUDGET_CULL, MATERIAL_MASKS, PACKED_WORDS[0]] {
                assert!(!raw_program(digest));
                assert!(!raw_reflections_for(&container(digest)));
            }
            assert!(sample_cycle([0x33, 0xf4, 0xd8, 0x6f, 0x45, 0xf9, 0x18, 0x6a, 0xbc, 0x1f, 0xce, 0x2d, 0x84, 0x3c, 0x01, 0x8b]).is_none());
        });
    }

    #[test]
    fn on_changes_only_the_reflection_programs() {
        with_rr_raw(true, || {
            for digest in [RAY_BUDGET_CULL, MATERIAL_MASKS, PACKED_WORDS[0], *PACKED_WORDS.last().unwrap()] {
                assert!(raw_program(digest));
                assert!(raw_reflections_for(&container(digest)));
            }
            assert!(!raw_program([0; 16]));
            // Not a DXBC container: never one of its own.
            assert!(!raw_reflections_for(&RAY_BUDGET_CULL));
            let opaque = [0x33, 0xf4, 0xd8, 0x6f, 0x45, 0xf9, 0x18, 0x6a, 0xbc, 0x1f, 0xce, 0x2d, 0x84, 0x3c, 0x01, 0x8b];
            assert!(ray_numbers(opaque) == Some(RayPass::Opaque));
            assert_eq!(sample_cycle(opaque).map(|c| c.table), Some(0x1930));
        });
    }
}
