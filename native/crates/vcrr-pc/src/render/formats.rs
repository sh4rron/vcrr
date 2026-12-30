//! The engine's formats as this card has them. Pipelines, textures and views must agree, so all of them ask here.
//!
//! Two kinds of the engine's formats are not to be had:
//!
//! * **16-bit depth with stencil** (118, and 119 and 120 for its two halves) is no format of D3D12. The 32-bit ones stand in: compute
//!   programs of the engine's write both halves of such a texture, and what a card copies into a depth texture from another one is only this
//!   depth and no 24-bit one (`textures.rs`). The engine keeps the kind of light of each texel there as a depth and draws where it is equal:
//!   both sides are the same product of the same whole number, so they are equal bit for bit. Other programs make the number of it again, and cut
//!   what is behind the point: a 24-bit depth gives 3.99994 for 4, and the program of the distant windows' lights then finds no window (VCRR's
//!   classic renderer has such a depth, and shows all of them lit). The shadows of lamps and headlights are drawn
//!   with a depth bias, in steps of the engine's format: [`depth_bias`].
//! * **Formats a card may read and not draw to** ([`STAND_INS`]; NVIDIA's cards). The engine has full-screen targets in them, and a texture
//!   of a format the card does not draw to cannot be made at all. Another format with the same channels, no less exact, stands in.
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

/// What stands in for a target: every value of the 4-bit and the shared-exponent format is one of the other's, a 5-bit one within 1/510.
const STAND_INS: [(DXGI_FORMAT, DXGI_FORMAT); 3] = [
    (DXGI_FORMAT_B5G5R5A1_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM),
    (DXGI_FORMAT_B4G4R4A4_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM),
    (DXGI_FORMAT_R9G9B9E5_SHAREDEXP, DXGI_FORMAT_R16G16B16A16_FLOAT),
];

/// The formats of one card.
#[derive(Clone, Copy, Debug)]
pub struct Formats {
    /// Which of [`STAND_INS`] it needs.
    needed: [bool; STAND_INS.len()],
}

impl Formats {
    pub fn of(device: &ID3D12Device) -> Self {
        // The engine draws to such a texture or writes it from a compute program, the same texture both ways.
        let both = D3D12_FORMAT_SUPPORT1_RENDER_TARGET | D3D12_FORMAT_SUPPORT1_TYPED_UNORDERED_ACCESS_VIEW;
        Self {
            needed: STAND_INS.map(|(format, _)| {
                let mut support = D3D12_FEATURE_DATA_FORMAT_SUPPORT { Format: format, ..Default::default() };
                // SAFETY: a question into a structure of ours, of its size.
                let asked = unsafe { device.CheckFeatureSupport(D3D12_FEATURE_FORMAT_SUPPORT, (&raw mut support).cast(), size_of_val(&support) as u32) };
                asked.is_err() || support.Support1 & both != both
            }),
        }
    }

    /// The format of a target or of a texture compute programs write, for the engine's `format`.
    pub fn target(&self, format: DXGI_FORMAT) -> DXGI_FORMAT {
        let stand_in = STAND_INS.iter().zip(self.needed).find(|((of, _), needed)| *needed && *of == format);
        stand_in.map_or(plain(format), |((_, stand_in), _)| *stand_in)
    }
}

/// A depth bias the engine gives in steps of its depth format, in steps of ours. One of 16 bits is 256 of a 32-bit depth between a half and
/// one, where one step of those is 2^-24; nearer to zero ours are finer, and the bias is less than the engine's, never more. VCRR has the
/// same number for the 24-bit depth it takes instead (`crates/vcrr-gpu/src/pipeline/host.rs`, adapted from upstream v0.8.1 by Beer,
/// GPL-3.0-or-later). `VCRR_D16_BIAS=0`: the engine's number as it is.
pub fn depth_bias(format: DXGI_FORMAT, bias: i32) -> i32 {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let on = || *ON.get_or_init(|| !matches!(std::env::var("VCRR_D16_BIAS").as_deref().map(str::trim), Ok("0" | "off")));
    if format.0 == 118 && bias != 0 && on() { bias.saturating_mul(256) } else { bias }
}

/// The format of anything else (depth, a texture that is only read, a vertex value) for the engine's `format`.
pub fn plain(format: DXGI_FORMAT) -> DXGI_FORMAT {
    match format.0 {
        118 => DXGI_FORMAT_D32_FLOAT_S8X24_UINT,
        119 => DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS,
        120 => DXGI_FORMAT_X32_TYPELESS_G8X24_UINT,
        _ => format,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_the_card_does_not_have_gets_its_stand_in() {
        let (refusing, taking) = (Formats { needed: [true; 3] }, Formats { needed: [false; 3] });
        assert_eq!(refusing.target(DXGI_FORMAT_B5G5R5A1_UNORM), DXGI_FORMAT_R8G8B8A8_UNORM);
        assert_eq!(refusing.target(DXGI_FORMAT_R9G9B9E5_SHAREDEXP), DXGI_FORMAT_R16G16B16A16_FLOAT);
        assert_eq!(taking.target(DXGI_FORMAT_B4G4R4A4_UNORM), DXGI_FORMAT_B4G4R4A4_UNORM);
        for f in [DXGI_FORMAT_R11G11B10_FLOAT, DXGI_FORMAT_UNKNOWN, DXGI_FORMAT_R8_UINT] {
            assert_eq!((refusing.target(f), plain(f)), (f, f));
        }
        assert_eq!([118, 119, 120].map(|f| plain(DXGI_FORMAT(f)).0), [20, 21, 22]);
        assert_eq!(refusing.target(DXGI_FORMAT(118)), DXGI_FORMAT_D32_FLOAT_S8X24_UINT);
    }

    /// The engine keeps a number as a depth, and its programs take it back by cutting. (Its numbers are small: a material's class, in thirties.)
    #[test]
    fn a_number_kept_as_a_depth_comes_back_as_it_was() {
        let cut = |depth: f32| (depth * 65535.0) as u32;
        // The product with the float nearest 1/65535 is how the engine makes the depth.
        let kept = |n: u32| n as f32 * f32::from_bits(0x3780_0080);
        assert!((0..=256).all(|n| cut(kept(n)) == n));
        // A depth of 24 bits is not enough: the distant windows are 4.
        let in_24_bits = |depth: f32| (f64::from(depth) * 16_777_215.0).round() / 16_777_215.0;
        assert_eq!([4, 5, 30, 35].map(|n| cut(in_24_bits(kept(n)) as f32)), [3, 4, 29, 34]);
    }

    #[test]
    fn a_bias_is_as_large_as_in_the_engines_depth() {
        assert_eq!([-4, 0, 3, i32::MIN].map(|b| depth_bias(DXGI_FORMAT(118), b)), [-1024, 0, 768, i32::MIN]);
        assert_eq!([40, 55, 20].map(|f| depth_bias(DXGI_FORMAT(f), -4)), [-4; 3]);
    }

    /// Whatever stands in is a format every card of D3D12 both draws to and writes.
    #[test]
    fn the_stand_ins_can_be_drawn_to() {
        let Some(device) = crate::d3d::tests::device() else { return };
        let formats = Formats::of(&device);
        for (format, _) in STAND_INS {
            let mut support = D3D12_FEATURE_DATA_FORMAT_SUPPORT { Format: formats.target(format), ..Default::default() };
            // SAFETY: as in `Formats::of`.
            unsafe { device.CheckFeatureSupport(D3D12_FEATURE_FORMAT_SUPPORT, (&raw mut support).cast(), size_of_val(&support) as u32) }.unwrap();
            assert_ne!(support.Support1 & D3D12_FORMAT_SUPPORT1_RENDER_TARGET, D3D12_FORMAT_SUPPORT1_NONE);
            assert_ne!(support.Support1 & D3D12_FORMAT_SUPPORT1_TYPED_UNORDERED_ACCESS_VIEW, D3D12_FORMAT_SUPPORT1_NONE);
        }
    }
}
