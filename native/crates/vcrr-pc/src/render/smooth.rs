// SPDX-License-Identifier: GPL-3.0-or-later
// PengVIn 0.3.3 (868b0c8, external/fog), adapted for Direct3D 12 by upstream in upstream (3392ea7e).
//! Optional fog and smoke filter after the engine's reconstruction dispatch.
//! F1 changes take effect on the next matching dispatch. If a resource is missing,
//! the engine's result stays intact and the log records the first failure.
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};

use super::engine::Pipe;
use super::recorder::Recorder;
use super::textures::Tex;

mod fog;

static FOG: AtomicBool = AtomicBool::new(false);

/// The player wants the pattern in fog and smoke evened out, or not.
pub(crate) fn ask_fog(on: bool) {
    FOG.store(on, Relaxed);
}

fn held<T>(lock: &'static Mutex<T>) -> MutexGuard<'static, T> {
    lock.lock().unwrap_or_else(|e| e.into_inner())
}

fn size(tex: &Tex) -> [u32; 2] {
    [tex.title.width as u32, tex.title.height]
}

/// Says once that it went well, and once why it did not.
fn said(once: &AtomicU8, what: &str, done: Result<(), String>) {
    match done {
        Ok(()) if once.fetch_or(1, Relaxed) & 1 == 0 => tracing::info!("{what}: filtered"),
        Err(why) if once.fetch_or(2, Relaxed) & 2 == 0 => tracing::warn!("{what}: left as the game made it: {why}"),
        _ => {}
    }
}

impl Recorder {
    /// Run only after a program that finishes reconstructing the fog.
    ///
    /// # Safety
    /// Called at the end of [`Recorder::dispatch`], while its bindings are current.
    /// The filter may end the recorder's current list.
    #[inline]
    pub(super) unsafe fn smooth(&mut self, pipe: Pipe) {
        static SAID: AtomicU8 = AtomicU8::new(0);
        if !FOG.load(Relaxed) {
            return;
        }
        let Some(moved) = self.hashes()[0].and_then(fog::after) else { return };
        // SAFETY: the dispatch has just run and its bindings are still current.
        said(&SAID, "fog and smoke", unsafe { self.even_fog(pipe, moved) });
    }
}

#[cfg(test)]
#[path = "smooth_tests.rs"]
pub(crate) mod tests;
