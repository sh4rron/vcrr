//! upstream cd1ef4b, 637c992 and f45d664 (GPL-3.0-or-later).
//! Programs of ours that were put right after packs with them were made.
//!
//! A pack is made once on the player's PC, which takes minutes, and has our own programs (`shaders/replace`) as they were then. A newer one of these
//! runs in the place of the pack's without a new pack: it binds what the pack's own binds ([`declared`]), so the pack's binding data holds for it.
//! Where the pack's code declares anything else, the pack's runs. VCRR keeps the original shader sources unchanged.
//!
//! What was put right:
//! * the sorting of tiles for projected decals, translated: with waves of 32 a tile of two objects, one in its upper and one in its lower half,
//!   was taken for one, and whole squares of 8 by 8 pixels lost their stains. Ours; its source is beside it in `shaders/programs`;
//! * what the frames before leave of the light from other surfaces: on shelves, caps and all else that is small, and wherever the view moves, it was
//!   forgotten after a frame or two, and soft spots of shadow or light came and went there, most of all with DLSS and Ray Reconstruction. From Beer 0.15.6
//!   (Beer-XOF, GPL-3.0-or-later), with rules against light that stays behind vehicles from Fidelity (808squigg, GPL-3.0-or-later) and of our own;
//!   the source says what was changed. `VCRR_STEADY_INDIRECT_LIGHT=1`, a switch in the launcher (off by default), enables it instead of the pack's own.
//!
//! upstream has seven more here: the five shadows of local lights (external #2460) and their two filters (external #4057). VCRR's packs have those
//! already, in versions of its own that are faster, so they stay out.
//!
//! It is made with `dxc -T cs_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -Qstrip_debug shaders/programs/<hash>.compute.hlsl`,
//! the second with `-Gis` too, as Beer makes it.
use std::sync::OnceLock;

use super::desc::Stage;

/// What the frames before leave of the light from other surfaces.
const LIGHT: u64 = 0x34fb_51b8_a031_2e82;

/// Compute programs by hash, each in the forms a pack may have it in.
static RENEWED: [(u64, &[&[u8]]); 2] = [
    (0x0e90_505e_ff27_4aa4, &[include_bytes!("../../shaders/programs/0e90505eff274aa4.dxil")]),
    (LIGHT, &[include_bytes!("../../shaders/programs/34fb51b8a0312e82.dxil")]),
];

fn off(said: &str) -> bool {
    matches!(said.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")
}

/// Whether the pack's own [`LIGHT`] runs instead of the steady indirect-light resolve
/// (steady indirect light is ON by default to prevent background GI flickering under DLSS/RR;
/// `VCRR_STEADY_INDIRECT_LIGHT=0` restores the stock short-history shader).
fn light_stays() -> bool {
    static STAYS: OnceLock<bool> = OnceLock::new();
    *STAYS.get_or_init(|| {
        let disabled = std::env::var("VCRR_STEADY_INDIRECT_LIGHT").is_ok_and(|v| off(&v));
        if disabled {
            tracing::info!("PC renderer: VCRR_STEADY_INDIRECT_LIGHT is off: light from other surfaces keeps as few frames as the title does");
        } else {
            tracing::info!("PC renderer: steady indirect light active (VCRR_STEADY_INDIRECT_LIGHT=0 to opt out)");
        }
        disabled
    })
}

/// Another name when others of these run, as [`super::pack::ours`]: after an update, or after the player's switch, the programs are compiled before
/// play and not in it.
pub(super) fn named() -> super::compiled::Name {
    named_without(light_stays().then_some(LIGHT))
}

fn named_without(stays: Option<u64>) -> super::compiled::Name {
    use super::compiled::{NAMELESS, name};
    RENEWED.iter().filter(|r| Some(r.0) != stays).fold(NAMELESS, |of, (hash, forms)| {
        forms.iter().fold(name(of, &hash.to_le_bytes()), |of, code| name(of, blake3::hash(code).as_bytes()))
    })
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// A part of a program's container.
fn part<'a>(code: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    let parts = word(code, 28)?.min(64) as usize;
    let part = (0..parts).filter_map(|i| word(code, 32 + 4 * i)).map(|at| at as usize).find(|&at| code.get(at..at + 4) == Some(name))?;
    code.get(part + 8..part + 8 + word(code, part + 4)? as usize)
}

/// Whether a program wants a card that traces rays out of it (`D3D_SHADER_REQUIRES_RAYTRACING_TIER_1_1`). A pack for a card without has none.
fn traces(code: &[u8]) -> bool {
    part(code, b"SFI0").and_then(|wants| word(wants, 0)).is_some_and(|wants| wants & 0x10_0000 != 0)
}

/// Resource binding signature of everything a program declares to bind (the `PSV0` part of its container), in order:
/// `[ResType, Space, LowerBound, UpperBound, ResKind, ResFlags]` (where `ResKind`/`ResFlags` come from `PSVResourceBindInfo1`
/// when `entry_size >= 24`, preventing a `Texture2D` from ever matching a `TypedBuffer` at the same register/space).
fn declared(code: &[u8]) -> Option<Vec<[u32; 6]>> {
    let data = part(code, b"PSV0")?;
    let list = 4 + word(data, 0)? as usize;
    let count = word(data, list)? as usize;
    if count == 0 {
        return Some(Vec::new());
    }
    let size = word(data, list + 4)? as usize;
    if size < 16 || count > data.len().saturating_sub(list + 8) / size {
        return None;
    }
    let mut all = (0..count)
        .map(|n| {
            let at = list + 8 + n * size;
            let kind = if size >= 20 { word(data, at + 16)? } else { 0 };
            let flags = if size >= 24 { word(data, at + 20)? } else { 0 };
            Some([word(data, at)?, word(data, at + 4)?, word(data, at + 8)?, word(data, at + 12)?, kind, flags])
        })
        .collect::<Option<Vec<_>>>()?;
    all.sort_unstable();
    Some(all)
}

/// The newer code for program `hash`, of which a pack has `code`.
pub(super) fn of(hash: u64, stage: Stage, code: &[u8]) -> Option<&'static [u8]> {
    of_with(hash, stage, code, light_stays())
}

fn of_with(hash: u64, stage: Stage, code: &[u8], stays: bool) -> Option<&'static [u8]> {
    if stage != Stage::Compute || hash == LIGHT && stays {
        return None;
    }
    let forms = RENEWED.iter().find(|r| r.0 == hash)?.1;
    let there = declared(code)?;
    forms.iter().copied().find(|new| declared(new).as_ref() == Some(&there) && (traces(code) || !traces(new)))
}

#[cfg(test)]
mod light;
#[cfg(test)]
mod tiles;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_program_takes_the_place_of_one_that_binds_the_same() {
        for (hash, forms) in RENEWED {
            for (n, form) in forms.iter().enumerate() {
                assert!(form.starts_with(b"DXBC") && u32::from_le_bytes(form[24..28].try_into().unwrap()) as usize == form.len(), "{hash:016x}");
                assert!(!declared(form).unwrap().is_empty());
                // Each form for its own kind of pack, whatever else is in the code there.
                assert_eq!(of_with(hash, Stage::Compute, form, false).unwrap().as_ptr(), forms[n].as_ptr(), "{hash:016x}");
            }
            assert!(of_with(hash, Stage::Pixel, forms[0], false).is_none());
        }
        let light_form = RENEWED.iter().find(|r| r.0 == LIGHT).unwrap().1[0];
        assert!(of_with(LIGHT, Stage::Compute, light_form, true).is_none());
    }

    #[test]
    fn the_light_is_left_to_the_pack_only_where_that_is_asked_for() {
        assert!(["0", " off ", "OFF", "false", "no"].iter().all(|said| off(said)));
        assert!(!["", "1", "on", "true", "yes"].iter().any(|said| off(said)));
    }

    #[test]
    fn another_choice_has_another_name() {
        let names = [None, Some(LIGHT), Some(RENEWED[0].0)].map(named_without);
        assert!(names[0] != names[1] && names[1] != names[2] && names[0] != names[2]);
        assert_eq!(names[0], named_without(Some(0)), "one that is not here changes nothing");
    }

    #[test]
    fn one_that_binds_anything_else_stays() {
        let (hash, forms) = RENEWED[0];
        let mut other = forms[0].to_vec();
        let part = other.windows(4).position(|w| w == b"PSV0").unwrap() + 8;
        let list = part + 4 + u32::from_le_bytes(other[part..part + 4].try_into().unwrap()) as usize;
        other[list + 8 + 8] ^= 1;
        assert!(of(hash, Stage::Compute, &other).is_none());
        assert!(of(hash, Stage::Compute, b"no container").is_none());
        assert!(of(hash ^ 1, Stage::Compute, forms[0]).is_none());
        for n in 0..forms[0].len().min(4096) {
            let _ = declared(&forms[0][..n]);
        }
    }

    #[test]
    fn one_with_different_resource_kind_stays() {
        let (hash, forms) = RENEWED[0];
        let mut other = forms[0].to_vec();
        let psv = other.windows(4).position(|w| w == b"PSV0").unwrap() + 8;
        let list = psv + 4 + u32::from_le_bytes(other[psv..psv + 4].try_into().unwrap()) as usize;
        let entry_size = u32::from_le_bytes(other[list + 4..list + 8].try_into().unwrap()) as usize;
        assert!(entry_size >= 24, "expected PSVResourceBindInfo1 (24-byte entries)");
        // Flip ResKind (Texture2D vs TypedBuffer) on the first resource binding while keeping ResType/Space/Register identical.
        other[list + 8 + 16] ^= 1;
        assert!(of(hash, Stage::Compute, &other).is_none());
    }

    /// The pack of this PC has every one of them in a form there is a newer one for.
    #[test]
    #[ignore = "needs the pack of the game's programs"]
    fn every_one_has_its_place_in_the_real_pack() {
        let pack = super::super::pack::Pack::open(&super::super::pack::tests::real()).unwrap();
        for (hash, forms) in RENEWED {
            let program = pack.program(hash, Stage::Compute).unwrap();
            let code = &program.code[..];
            // With steady light off, check that the pack still accepts the contact fix when enabled.
            let replacement = of_with(hash, Stage::Compute, code, false).unwrap();
            assert!(forms.contains(&replacement), "{hash:016x}");
            if hash != LIGHT || !light_stays() {
                assert!(code == replacement, "{hash:016x}");
            }
        }
    }
}
