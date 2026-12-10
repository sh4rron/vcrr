//! The fed graphics heap's copies (`crate::heapfeed`) sent to the copy queue as they come, by a
//! thread of their own, in place of all at once ahead of the next submission.
//!
//! In play the title announces some 7,000 ranges of its graphics heap a frame. Sent ahead of each
//! submission, their copies cost the submitting thread milliseconds of recording, and the card's
//! graphics queue stood behind the copy queue for as long as the copies took, as they had only
//! just been sent. Here a thread wakes every [`EVERY`], and under the submission lock sends what
//! is queued as copies ahead of the next submission (the number the next one will take): the
//! same copies, in the same order against every submission as before, only sent earlier, so the
//! copy queue runs them beside the graphics queue's work and the next submission's wait for them
//! (`Host::behind_copies`) mostly finds them done.
//!
//! What the copies read must stay until they have run: the staging arenas are taken by the next
//! submission (`crate::staging`), and every submission from it on goes behind the copies (the
//! present's copy too, `Host::execute_own`, while this is on), so they have run when it has
//! finished; the upload buffers of their own are kept here until the copy queue's fence says so.

use super::*;

/// How often the thread looks for queued copies.
const EVERY: std::time::Duration = std::time::Duration::from_millis(1);

/// Whether the heap's copies are sent as they come (`VCRR_HEAP_FEED_EARLY`).
pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = vcrr_core::switch::on("VCRR_HEAP_FEED_EARLY");
        tracing::info!(on, "perf: the fed heap's copies sent as they come (VCRR_HEAP_FEED_EARLY, off unless set)");
        on
    })
}

/// Upload buffers of their own that copies sent here read, with the copy fence's value behind them.
static KEPT: Mutex<Vec<(u64, Vec<ID3D12Resource>)>> = Mutex::new(Vec::new());

/// Starts the thread, once.
pub(super) fn start() {
    static STARTED_THREAD: std::sync::Once = std::sync::Once::new();
    STARTED_THREAD.call_once(|| {
        let spawned = std::thread::Builder::new().name("vcrr heap feeder".into()).spawn(|| {
            let Some(host) = host_if_initialized() else { return };
            tracing::info!("heap feeder: the fed heap's copies go to the copy queue as they come");
            loop {
                std::thread::sleep(EVERY);
                host.feed_early();
            }
        });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "heap feeder: the thread could not start");
        }
    });
}

impl Host {
    /// What is queued of the heap's copies, to the copy queue ahead of the next submission.
    fn feed_early(&self) {
        if crate::heapfeed::queued() {
            let _zone = vcrr_tracy::zone!("heap feeder: send");
            let submitted = self.submitted.lock().unwrap_or_else(|e| e.into_inner());
            // Under the lock the next submission's number is this one more.
            let next = STARTED.load(Ordering::SeqCst) + 1;
            if let Some((queued, buffer)) = crate::heapfeed::take_for_send(next) {
                let copies: Vec<CopyRef<'_>> = queued
                    .iter()
                    .map(|q| CopyRef { class: CopyClass::Heap, to: &buffer, from: &q.buffer, offset: q.offset, at: q.at, len: q.len })
                    .collect();
                self.copy_send_queue(next, &copies);
                self.signal_copies();
                let value = self.copy_sent.load(Ordering::Acquire);
                drop(copies);
                let own: Vec<ID3D12Resource> = queued.into_iter().filter(|q| q.arena.is_none()).map(|q| q.buffer).collect();
                if !own.is_empty() {
                    KEPT.lock().unwrap_or_else(|e| e.into_inner()).push((value, own));
                }
            }
            drop(submitted);
        }
        // SAFETY: a plain query.
        let reached = unsafe { self.copy_fence.GetCompletedValue() };
        let gone: Vec<_> = {
            let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
            let done = kept.partition_point(|(value, _)| *value <= reached);
            kept.drain(..done).collect()
        };
        drop(gone);
    }
}
