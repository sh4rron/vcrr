//! The raw sun shadow for Ray Reconstruction (`VCRR_RR_SUN_RAW=1`, off by default).
//!
//! The title denoises its ray-traced sun shadow before the lighting reads it: the programs that
//! trace it keep a mean of each pixel's last results, the passes after them blur it by a width
//! those programs write for each 8 x 8 block, and in a block whose flags ask for it every frame's
//! rays take the same slice of the title's noise, for the blur to smooth. Ray Reconstruction is a
//! denoiser of its own and is given the finished frame, so it gets a shadow another denoiser has
//! already been over (NVIDIA's DLSS-RR guide, 3.5: it "allows turning off other denoising passes"
//! and expects the samples).
//!
//! With the switch, while Ray Reconstruction takes the frames, the programs that trace every pixel
//! of their tiles ([`PROGRAMS`]: the `RTShadowTrace32TemporalHQ` and `RTShadowTrace32HQ`
//! replacements in their four forms, and the two tiled half-rate ones, which then run the code of
//! their full-rate siblings) keep this frame's result alone, write no blur width and draw each
//! pixel's own texel of the noise each frame (`shaders/replace/sun_rr.hlsli`). They are told by a
//! word in their user data ([`DWORD`]) and given a seed in the next ([`SEED_DWORD`]), which the
//! draw state writes where it fills a program's user data (`crate::draw`): [`ON`] and the count of
//! upscaler dispatches while the last dispatch was Ray Reconstruction's, 0 and 0 while it was Super
//! Resolution's. Without the switch nothing is written, and the programs read are their own
//! versions, which do not read the dwords at all (the code that does is in their `.sunrr.hlsl`
//! versions, read in place of them only with the switch on).
//!
//! The lower ray rates trace one pixel in two, four or eight each frame and fill the others from
//! their history, so what they store is not a sample of this frame. With the switch the passes that
//! sort the screen's tiles by rate give every traced tile the class of the fullest rate (the
//! translator's `SUN_FULL_RATE` rules, beer-shader's `emit/by_hash.rs`), and the two tiled
//! half-rate programs, which the title may pick for that class, run the full-rate code
//! (`<hash>.compute.sunrr.hlsl`, read in place of their own only with the switch on). Every pixel
//! is traced: slower.
//!
//! The word follows the last upscaler dispatch recorded, so a frame Super Resolution takes back
//! has its sun shadow unblurred once.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// The programs, sorted: `RTShadowTrace32TemporalHQ` and `RTShadowTrace32HQ` in their plain,
/// `_Tiled`, `FarOnly` and `_TiledFarOnly` forms, and `RTShadowTrace32TemporalHQ_OneOver2RPP_Tiled`
/// and `_TiledFarOnly` (ffd9788ba9fec033, a41f0b553a07e79d), which with the switch run the code of
/// `RTShadowTrace32TemporalHQ_Tiled` and `_TiledFarOnly`.
pub(crate) const PROGRAMS: [&str; 10] = [
    "1250dc0656b3c091",
    "43ce3255529b200a",
    "534b3645dd344ab2",
    "813783478ebb80e6",
    "881646f629ed5b13",
    "a41f0b553a07e79d",
    "b1e1f8b58b12a8bb",
    "e9c39e7efe3c508d",
    "fb515ca95d694c18",
    "ffd9788ba9fec033",
];

/// The user-data dword the word is written at. None of the programs reads dwords 0 to 3 (their
/// first is 4, a view table); a dword the draw state does not fill is 0.
pub(crate) const DWORD: usize = 0;

/// The word while Ray Reconstruction takes the frames: `SUN_RR_ON` of `sun_rr.hlsli`. Not 1: only
/// this value turns the change on.
pub(crate) const ON: u32 = 0x5252_3173;

/// The user-data dword the frame's seed is written at, beside the word's: none of the programs
/// reads it either.
pub(crate) const SEED_DWORD: usize = 1;

/// The last upscaler dispatch was Ray Reconstruction's.
static TAKES: AtomicBool = AtomicBool::new(false);
/// Upscaler dispatches recorded, one a frame: the frame's seed.
static FRAMES: AtomicU32 = AtomicU32::new(0);

/// The switch, read once: on only when set to 1, on or true.
pub(crate) fn on() -> bool {
    static ON_: OnceLock<bool> = OnceLock::new();
    *ON_.get_or_init(|| {
        matches!(
            std::env::var("VCRR_RR_SUN_RAW").as_deref().map(str::trim).map(str::to_ascii_lowercase).as_deref(),
            Ok("1" | "on" | "true")
        )
    })
}

/// An upscaler dispatch was recorded: by Ray Reconstruction, or by Super Resolution.
pub(crate) fn upscaled(by_ray_reconstruction: bool) {
    if !on() {
        return;
    }
    TAKES.store(by_ray_reconstruction, Relaxed);
    FRAMES.fetch_add(1, Relaxed);
}

/// The word for a frame: [`ON`] where Ray Reconstruction took the last one.
fn value(takes: bool) -> u32 {
    if takes { ON } else { 0 }
}

/// For an execution of the compute program `hash`: the user-data dwords to write and their values,
/// the word and the frame's seed (0 with a word of 0), with the switch on, Ray Reconstruction ready
/// and the program one of [`PROGRAMS`]. Otherwise nothing is written.
pub(crate) fn words(hash: &str) -> Option<[(usize, u32); 2]> {
    if !on() {
        return None;
    }
    PROGRAMS.binary_search(&hash).ok()?;
    if !super::ready() {
        return None;
    }
    let word = value(TAKES.load(Relaxed));
    let seed = if word == ON { FRAMES.load(Relaxed) } else { 0 };
    if word == ON {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::info!(
                "Ray Reconstruction: raw sun shadow: the sun shadow programs that trace every pixel run without \
                 the title's averaging and blur, each pixel's noise its own each frame (VCRR_RR_SUN_RAW, said once)"
            );
        }
    }
    Some([(DWORD, word), (SEED_DWORD, seed)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_programs_are_sorted_and_each_is_there_once() {
        assert!(PROGRAMS.windows(2).all(|w| w[0] < w[1]));
        let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        assert!(PROGRAMS.iter().all(|p| p.len() == 16 && p.bytes().all(hex)));
    }

    #[test]
    fn the_word_is_on_only_where_ray_reconstruction_took_the_last_frame() {
        assert_eq!(value(true), ON);
        assert_eq!(value(false), 0);
        // Not a value a dword left alone would hold by chance: not 0, not 1, not a float's 1.0.
        assert!(ON != 0 && ON != 1 && ON != 1.0f32.to_bits());
        assert_eq!((DWORD, SEED_DWORD), (0, 1));
    }

    #[test]
    fn nothing_is_written_without_the_switch() {
        // No test sets VCRR_RR_SUN_RAW.
        if !on() {
            for p in PROGRAMS {
                assert_eq!(words(p), None, "{p}");
            }
        }
    }
}
