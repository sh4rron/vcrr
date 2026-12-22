//! Everything specific to the title: its container formats, build
//! identities, and the hooks we place in its code (located by per-build
//! offsets or byte-pattern signatures).

pub mod hooks;
pub mod mips;
pub mod prompts;
pub mod seed_pipelines;
pub mod settings;
pub mod sgd5;
pub mod subrender;

/// A byte patch checked against expected title code before applying.
#[derive(Debug, Clone, Copy)]
pub struct CodePatch {
    pub name: &'static str,
    pub rva: usize,
    pub expect: &'static [u8],
    pub write: &'static [u8],
}

const HALF_GRID: &[u8] = &[1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0];
const FULL_GRID: &[u8] = &[0; 12];

/// A specific build of the title executable we know how to run.
#[derive(Debug, Clone, Copy)]
pub struct KnownBuild {
    /// Our own label, e.g. "1.0.0 retail".
    pub label: &'static str,
    /// BLAKE3 of the original executable, hex.
    pub blake3: &'static str,
    /// Checked offsets for the button prompt hook.
    pub key_prompts: prompts::HookOffsets,
    /// Pipeline keys its draws asked for in earlier runs.
    pub seed_pipelines: seed_pipelines::SeedPipelines,
    /// Beer 0.13.2 raw reflections patches (`reflection_filter` off).
    pub raw_reflections: &'static [CodePatch],
    /// Beer 0.13.2 raw shadow masks patches (`shadow_filter` off).
    pub raw_shadows: &'static [CodePatch],
}

/// Builds we support.
pub const KNOWN_BUILDS: &[KnownBuild] = &[KnownBuild {
    label: "Xbox Series master",
    blake3: "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93",
    key_prompts: prompts::HookOffsets {
        movie_address_builder: prompts::PointerOffset(0x62f_3388),
        string_assign: prompts::CodeOffset(0xeb_ba60),
        class_lookup: prompts::CodeOffset(0x58f_2b90),
        class_lookup_entry: &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x60],
    },
    seed_pipelines: seed_pipelines::XBOX_SERIES_MASTER,
    raw_reflections: &[
        CodePatch {
            name: "reflections: spatial filter off",
            rva: 0x15e_b674,
            expect: &[0x0f, 0x97, 0x05, 0xdd, 0x28, 0x56, 0x05],
            write: &[0xc6, 0x05, 0xdd, 0x28, 0x56, 0x05, 0x00],
        },
        CodePatch {
            name: "reflections: blur count 0",
            rva: 0x1ee_d726,
            expect: &[0x8b, 0x8d, 0x38, 0x01, 0x00, 0x00],
            write: &[0x31, 0xc9, 0x0f, 0x1f, 0x40, 0x00],
        },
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
    ],
    raw_shadows: &[
        CodePatch {
            name: "shadows: denoise stage not called",
            rva: 0x142_8187,
            expect: &[0xe8, 0xa4, 0x22, 0x00, 0x00],
            write: &[0x0f, 0x1f, 0x44, 0x00, 0x00],
        },
        CodePatch {
            name: "shadows: denoise stage not called (second mask)",
            rva: 0x142_81d4,
            expect: &[0xe8, 0x57, 0x22, 0x00, 0x00],
            write: &[0x0f, 0x1f, 0x44, 0x00, 0x00],
        },
    ],
}];

/// Looks up a build by the BLAKE3 hash of its executable.
pub fn identify(blake3_hex: &str) -> Option<&'static KnownBuild> {
    KNOWN_BUILDS
        .iter()
        .find(|b| b.blake3.eq_ignore_ascii_case(blake3_hex))
}
