//! The colours of characters' hair, taken when their upload is recorded.
//!
//! The title fills two small textures from a buffer every frame. Each character names rows of
//! them, and a row's place changes as characters come and go. The layer reads a texture's upload
//! at the submission; the title may by then have written the next frame's rows over the buffer
//! (at 30 fps it does), and hair is drawn with another row's colours, or flashes grey.
//!
//! The hair resolve's descriptor table tells which two textures they are ([`note`]). Uploads to
//! them are read at recording from then on (`crate::list`).

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use crate::descriptor::View;

/// Where the resolve's first table (root slot 0) holds their views, in bytes.
pub(crate) const VIEWS_AT: [u64; 2] = [31 * 32, 32 * 32];

/// The two textures, as the last resolve named them (0: none yet).
struct Tables([AtomicUsize; 2]);

static TABLES: Tables = Tables::new();

impl Tables {
    const fn new() -> Tables {
        Tables([const { AtomicUsize::new(0) }; 2])
    }

    fn note(&self, views: [Option<View>; 2]) {
        for (table, view) in self.0.iter().zip(views) {
            if let Some(View::Shader(resource, _)) = view
                && table.load(Relaxed) != resource
            {
                table.store(resource, Relaxed);
            }
        }
    }

    fn holds(&self, resource: usize) -> bool {
        resource != 0 && self.0.iter().any(|t| t.load(Relaxed) == resource)
    }

    /// The title released `resource`: a new object at its address is no table until a resolve
    /// names it.
    fn forget(&self, resource: usize) {
        for table in &self.0 {
            if table.load(Relaxed) == resource {
                // (A resolve on another thread may have named a new one meanwhile.)
                let _ = table.compare_exchange(resource, 0, Relaxed, Relaxed);
            }
        }
    }
}

/// Whether the program `hash` is one of the eight of the hair resolve.
pub(crate) fn resolves(hash: &str) -> bool {
    matches!(
        hash,
        "1c8165626a581de4"
            | "0ccc14877cbec21e"
            | "a83a0864ccef9b67"
            | "738350c1a01b713a"
            | "d240837d597ce9d1"
            | "f7fecc64e2b98ed5"
            | "0c0380d9ec648626"
            | "54bcc8478432ba15"
    )
}

/// The hair resolve runs with these views at [`VIEWS_AT`].
pub(crate) fn note(views: [Option<View>; 2]) {
    TABLES.note(views);
}

/// The title released the object `resource`.
pub(crate) fn forget(resource: usize) {
    if resource != 0 {
        TABLES.forget(resource);
    }
}

/// Whether an upload to `resource` is read when it is recorded: one of the two textures, and not
/// a buffer (a destination given as a placed `footprint`).
pub(crate) fn read_at_recording(footprint: bool, resource: usize) -> bool {
    let read = !footprint && TABLES.holds(resource);
    if read {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| tracing::info!("hair colours: their uploads are read at recording (said once)"));
    }
    read
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_textures_the_last_resolve_named_are_tables() {
        let tables = Tables::new();
        assert!(!tables.holds(0) && !tables.holds(0x10));
        tables.note([Some(View::Shader(0x10, None)), Some(View::Shader(0x20, None))]);
        assert!(tables.holds(0x10) && tables.holds(0x20) && !tables.holds(0x30));
        // A view that is missing or of another kind leaves the one known.
        tables.note([None, Some(View::Constant(0x30, 256))]);
        assert!(tables.holds(0x10) && tables.holds(0x20) && !tables.holds(0x30));
        tables.note([Some(View::Shader(0x40, None)), None]);
        assert!(tables.holds(0x40) && !tables.holds(0x10));
    }

    #[test]
    fn a_released_table_is_forgotten_and_only_it() {
        let tables = Tables::new();
        tables.note([Some(View::Shader(0x10, None)), Some(View::Shader(0x20, None))]);
        tables.forget(0x10);
        tables.forget(0x30);
        assert!(!tables.holds(0x10) && tables.holds(0x20));
        tables.note([Some(View::Shader(0x10, None)), None]);
        assert!(tables.holds(0x10) && tables.holds(0x20));
    }

    #[test]
    fn a_buffer_and_any_other_texture_are_read_at_the_submission() {
        TABLES.note([Some(View::Shader(0x7a10, None)), Some(View::Shader(0x7a20, None))]);
        assert!(read_at_recording(false, 0x7a10) && read_at_recording(false, 0x7a20));
        assert!(!read_at_recording(true, 0x7a10));
        assert!(!read_at_recording(false, 0x7a30) && !read_at_recording(false, 0));
        forget(0x7a10);
        assert!(!read_at_recording(false, 0x7a10) && read_at_recording(false, 0x7a20));
        forget(0x7a20);
    }

    #[test]
    fn the_resolve_is_told_by_its_whole_hash() {
        assert!(resolves("1c8165626a581de4") && resolves("54bcc8478432ba15"));
        assert!(!resolves("9a33a94e28209a2f") && !resolves("1c81") && !resolves(""));
    }
}
