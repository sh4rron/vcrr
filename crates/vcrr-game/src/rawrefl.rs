//! The title's code sites the raw reflections for Ray Reconstruction change, before it runs:
//! its reflection filters off, so that each pixel keeps its own ray and Ray Reconstruction denoises the reflections (`vcrr_shader::emit`
//! `rr_raw`). All of them or none: a title patched in part would trace for filters that are
//! gone or filter rays that are not there. On a card with room for
//! it the trace goes to the full grid too ([`CodePatch::full_grid`], `vcrr_gpu::rrraw::full_grid`),
//! a ray for every pixel. The full grid also needs the title's reflection
//! upscale switch off (`vcrr_hle::rtultra`) and the reflections at Ultra (`vcrr_hle::settings`).

/// Bytes at a code (or data) offset of the title image: what is there, what goes there.
#[derive(Debug, Clone, Copy)]
pub struct CodePatch {
    pub name: &'static str,
    pub rva: usize,
    pub expect: &'static [u8],
    pub write: &'static [u8],
}

impl CodePatch {
    /// A site that only the full reflection grid takes.
    pub fn full_grid(&self) -> bool {
        self.expect == HALF_GRID
    }
}

/// Three u32 fields of a reflection preset: 1 traces on the half grid, 0 on the full one.
const HALF_GRID: &[u8] = &[1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0];
const FULL_GRID: &[u8] = &[0; 12];

/// The sites of the Xbox Series master build.
pub const XBOX_SERIES_MASTER: &[CodePatch] = &[
    // `seta` -> `mov byte, 0` in the settings loader: the reflections take the plain resolve in
    // place of the spatial filter path.
    CodePatch {
        name: "reflections: spatial filter off",
        rva: 0x15e_b674,
        expect: &[0x0f, 0x97, 0x05, 0xdd, 0x28, 0x56, 0x05],
        write: &[0xc6, 0x05, 0xdd, 0x28, 0x56, 0x05, 0x00],
    },
    // The profile's blur count -> 0: no bilateral blur, no history update.
    CodePatch {
        name: "reflections: blur count 0",
        rva: 0x1ee_d726,
        expect: &[0x8b, 0x8d, 0x38, 0x01, 0x00, 0x00],
        write: &[0x31, 0xc9, 0x0f, 0x1f, 0x40, 0x00],
    },
    // The `je` past the camera-cut branch of the reflections' frame setup: their history is
    // invalid every frame.
    CodePatch {
        name: "reflections: camera cut each frame",
        rva: 0x22_af09,
        expect: &[0x0f, 0x84, 0x03, 0x01, 0x00, 0x00],
        write: &[0x66, 0x0f, 0x1f, 0x44, 0x00, 0x00],
    },
    CodePatch { name: "full-resolution reflection trace (low)", rva: 0x6b4_d780, expect: HALF_GRID, write: FULL_GRID },
    CodePatch { name: "full-resolution reflection trace (medium)", rva: 0x6b4_d880, expect: HALF_GRID, write: FULL_GRID },
    CodePatch { name: "full-resolution reflection trace (high)", rva: 0x6b4_d980, expect: HALF_GRID, write: FULL_GRID },
    CodePatch {
        name: "opaque reflections without screen-space tracing",
        rva: 0x359_2879,
        expect: &[0x0f, 0x93, 0xc0],
        write: &[0xb0, 0x00, 0x90],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_site_writes_as_many_bytes_as_it_checks_and_none_overlap() {
        for p in XBOX_SERIES_MASTER {
            assert_eq!(p.expect.len(), p.write.len(), "{}", p.name);
            assert_ne!(p.expect, p.write, "{}", p.name);
        }
        assert_eq!(XBOX_SERIES_MASTER.iter().filter(|p| p.full_grid()).count(), 3);
        let mut spans: Vec<(usize, usize)> = XBOX_SERIES_MASTER.iter().map(|p| (p.rva, p.rva + p.expect.len())).collect();
        spans.sort();
        assert!(spans.windows(2).all(|w| w[0].1 <= w[1].0));
    }
}
