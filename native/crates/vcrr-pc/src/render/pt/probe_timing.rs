//! Opt-in GPU timestamps. A sample is mapped only after all lists through its
//! recording time have completed. Ticks are kept in the recording queue's units.
use super::reservoir::{allocate_buffer, buffer_desc};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use windows::Win32::Graphics::Direct3D12::*;
static TOTAL: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
static COUNT: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

pub(super) struct Timestamp {
    heap: ID3D12QueryHeap,
    read: ID3D12Resource,
    site: usize,
    resolved: std::cell::Cell<bool>,
}
impl Timestamp {
    pub(super) fn new(device: &ID3D12Device, site: usize) -> Result<Option<Self>, String> {
        if !super::config::opted_in(std::env::var_os("VCRR_PT_TIMESTAMPS").as_deref()) {
            return Ok(None);
        }
        let mut heap = None;
        unsafe {
            device.CreateQueryHeap(
                &D3D12_QUERY_HEAP_DESC {
                    Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP,
                    Count: 2,
                    NodeMask: 0,
                },
                &mut heap,
            )
        }
        .map_err(|e| e.to_string())?;
        let read = allocate_buffer(
            device,
            &buffer_desc(16, D3D12_RESOURCE_FLAG_NONE),
            D3D12_HEAP_TYPE_READBACK,
            D3D12_RESOURCE_STATE_COPY_DEST,
        )
        .map_err(|e| format!("{e:?}"))?;
        Ok(Some(Self {
            heap: heap.ok_or("PT timestamp heap")?,
            read,
            site,
            resolved: std::cell::Cell::new(false),
        }))
    }
    pub(super) fn mark(&self, list: &ID3D12GraphicsCommandList, end: bool) {
        self.resolved.set(end);
        unsafe {
            list.EndQuery(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, u32::from(end));
            if end {
                list.ResolveQueryData(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, 0, 2, &self.read, 0);
            }
        }
    }
    pub(super) fn retire(&self) {
        // A cancelled split pass never emitted the closing timestamp.
        if !self.resolved.replace(false) {
            return;
        }
        let mut p = std::ptr::null_mut();
        // SAFETY: only after the recording lists have retired, precisely two ticks.
        unsafe {
            if let Err(error) = self.read.Map(0, None, Some(&mut p)) {
                tracing::warn!(%error,"PT timestamp readback");
                return;
            }
            let [a, b] = p.cast::<[u64; 2]>().read_unaligned();
            self.read.Unmap(0, Some(&D3D12_RANGE::default()));
            TOTAL[self.site].fetch_add(b.saturating_sub(a), Relaxed);
            COUNT[self.site].fetch_add(1, Relaxed);
        }
    }
}
pub fn report_exit() {
    for site in 0..3 {
        let samples = COUNT[site].load(Relaxed);
        if samples != 0 {
            tracing::info!(
                site,
                samples,
                gpu_ticks = TOTAL[site].load(Relaxed),
                "Native PT GPU timing"
            );
        }
    }
}
