//! Reflections as the rays found them, one for each pixel and nothing from the picture itself: what Ray Reconstruction wants to see ("Beer").
//!
//! Seven places of the engine's. Two leave out what smooths its reflections (with Ray Reconstruction the renderer does those anyway, `render::rr`), one
//! has it begin anew every frame, three take the half grid from the qualities low, medium and high, and one leaves the picture itself out as a source.
//!
//! **Nothing calls [`arm`] yet.** The engine's own programs would smooth such a picture badly: it belongs to a renderer that has the raw programs and
//! guides of `crates/vcrr-gpu/src/rrraw.rs`, holds the engine's upscaling off and its reflections at Ultra, and says before the engine runs that it does.
//!
//! From VCRR (`crates/vcrr-hle/src/rrtitle.rs`), after upstream v0.8.1 (GPL-3.0-or-later). Its look at which upscaler the engine takes is not
//! here: the renderer answers that itself (`render::upscaler`).
use std::sync::atomic::{AtomicBool, Ordering::*};

struct Site {
    name: &'static str,
    rva: usize,
    old: &'static [u8],
    new: &'static [u8],
}

const HALF: &[u8] = &[1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0];
const WHOLE: &[u8] = &[0; 12];

const SITES: [Site; 7] = [
    Site { name: "smoothing over time", rva: 0x015E_B674, old: &[0x0f, 0x97, 0x05, 0xdd, 0x28, 0x56, 0x05], new: &[0xc6, 0x05, 0xdd, 0x28, 0x56, 0x05, 0x00] },
    Site { name: "smoothing over the picture", rva: 0x01EE_D726, old: &[0x8b, 0x8d, 0x38, 0x01, 0x00, 0x00], new: &[0x31, 0xc9, 0x0f, 0x1f, 0x40, 0x00] },
    Site { name: "beginning anew", rva: 0x0022_AF09, old: &[0x0f, 0x84, 0x03, 0x01, 0x00, 0x00], new: &[0x66, 0x0f, 0x1f, 0x44, 0x00, 0x00] },
    Site { name: "the grid at low", rva: 0x06B4_D780, old: HALF, new: WHOLE },
    Site { name: "the grid at medium", rva: 0x06B4_D880, old: HALF, new: WHOLE },
    Site { name: "the grid at high", rva: 0x06B4_D980, old: HALF, new: WHOLE },
    Site { name: "the picture as a source", rva: 0x0359_2879, old: &[0x0f, 0x93, 0xc0], new: &[0xb0, 0x00, 0x90] },
];

static ARMED: AtomicBool = AtomicBool::new(false);

/// Whether the engine makes such reflections. (`ultra.rs` leaves its numbers for the smoothing alone then.)
#[allow(dead_code)]
pub(crate) fn armed() -> bool {
    ARMED.load(Acquire)
}

/// All of it or nothing. A place that has it already is as good as one that gets it.
///
/// # Safety
/// The program of this build is mapped at `base`, and nothing of it runs yet.
#[allow(dead_code)]
pub(crate) unsafe fn arm(base: usize) -> Result<(), String> {
    super::places()?;
    let mut to_do = Vec::new();
    for site in &SITES {
        // SAFETY: places in the program, by contract.
        let now = unsafe { std::slice::from_raw_parts((base + site.rva) as *const u8, site.old.len()) };
        if now == site.old {
            to_do.push(site);
        } else if now != site.new {
            return Err(format!("raw reflections: other code at +{:#x} ({})", site.rva, site.name));
        }
    }
    for (n, site) in to_do.iter().enumerate() {
        // SAFETY: just compared; nothing of it runs.
        if let Err(e) = unsafe { vcrr_loader::patch(base + site.rva, site.old, site.new) } {
            // SAFETY: what was written a moment ago.
            let back = to_do[..n].iter().filter(|s| unsafe { vcrr_loader::patch(base + s.rva, s.new, s.old) }.is_ok()).count();
            return Err(format!("raw reflections: +{:#x} ({}): {e}; {back} of {n} put back", site.rva, site.name));
        }
    }
    ARMED.store(true, Release);
    tracing::info!("the engine: reflections as the rays find them, one for each pixel");
    Ok(())
}

#[cfg(test)]
pub(super) fn places_changed() -> impl Iterator<Item = (usize, &'static [u8])> {
    SITES.iter().map(|s| (s.rva, s.new))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_as_long_as_what_was_there() {
        for site in &SITES {
            assert_eq!(site.old.len(), site.new.len(), "{}", site.name);
            assert_ne!(site.old, site.new);
        }
    }
}
