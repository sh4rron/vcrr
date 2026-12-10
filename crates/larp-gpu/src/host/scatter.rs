//! The fed graphics heap's copies (`crate::heapfeed`) as one compute pass on the graphics queue in
//! place of a `CopyBufferRegion` each on the copy queue.
//!
//! In play the title announces some 7,000 ranges of its graphics heap a frame (about 30 MB, a few
//! KB each). As copies they cost the submitting thread a few milliseconds of recording a frame, and
//! the copy queue milliseconds of running them that the graphics queue waited for. Here each
//! range is a 16-byte entry of a table in upload memory, and a group of 256 threads copies it:
//! the same bytes from the same upload memory to the same place, whole dwords stored and the
//! bytes of a dword the range only partly covers put in with an atomic and and or, so the bytes
//! of other ranges in that dword (written by other groups at the same time) are left as they are.
//!
//! Order is the copy queue's ([`super::copy_runs_core`]): a run's ranges write no byte twice and
//! run together; a byte two runs write is written by the later run last (a UAV barrier between
//! runs). A range larger than [`LARGE`] is a `CopyBufferRegion` in the same list, after its run's
//! dispatches and a barrier. On the graphics queue the copies are in order ahead of the
//! submission's lists, and the compute queue's next submissions go behind them as behind every
//! send of the layer's there (`Host::sends_signal`). Where the table's ring has no room, the
//! pass could not be made, or an offset does not fit in 32 bits, the copies go to the copy queue
//! as before.

use super::*;

/// A range longer than this is a `CopyBufferRegion` (the first fill of the heap, tens of MB).
const LARGE: u64 = 256 << 10;

/// The table ring's size: 16 bytes a range, 262,144 ranges, several frames of them.
const RING: u64 = 4 << 20;

/// The most groups of one dispatch (`D3D12_CS_DISPATCH_MAX_THREAD_GROUPS_PER_DIMENSION`).
const MOST_GROUPS: usize = 65_535;

/// Each group copies the range of its table entry (at, offset, length): 256 threads, a dword of
/// the destination each in turn.
const SCATTER: &str = r"
cbuffer K : register(b0) { uint first; uint unused; };
ByteAddressBuffer table : register(t0);
ByteAddressBuffer src : register(t1);
RWByteAddressBuffer dst : register(u0);

uint src_byte(uint s) { return (src.Load(s & ~3u) >> ((s & 3u) * 8u)) & 0xFFu; }

[numthreads(256, 1, 1)]
void main(uint3 g : SV_GroupID, uint3 t : SV_GroupThreadID) {
    uint4 e = table.Load4((first + g.x) * 16u);
    uint at = e.x;
    uint off = e.y;
    uint end = e.x + e.z;
    uint d0 = at >> 2;
    uint d1 = (end + 3u) >> 2;
    for (uint d = d0 + t.x; d < d1; d += 256u) {
        uint lo = max(d * 4u, at);
        uint hi = min(d * 4u + 4u, end);
        uint v = 0u;
        if (hi - lo == 4u) {
            // A whole dword: one load where the source is on 4 bytes too, else two and a shift
            // (both dwords hold bytes of the range).
            uint s = lo - at + off;
            uint sh = (s & 3u) * 8u;
            uint w0 = src.Load(s & ~3u);
            if (sh == 0u) {
                v = w0;
            } else {
                uint w1 = src.Load((s & ~3u) + 4u);
                v = (w0 >> sh) | (w1 << (32u - sh));
            }
            dst.Store(d * 4u, v);
        } else {
            uint mask = 0u;
            for (uint b = lo; b < hi; b++) {
                v |= src_byte(b - at + off) << ((b & 3u) * 8u);
                mask |= 0xFFu << ((b & 3u) * 8u);
            }
            uint was;
            dst.InterlockedAnd(d * 4u, ~mask, was);
            dst.InterlockedOr(d * 4u, v, was);
        }
    }
}
";

/// The pass and the table ring, made at the first send.
struct Scatter {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    _ring: ID3D12Resource,
    ring_gpu: u64,
    ring_data: *mut u8,
    /// Bytes handed out and given back, counted from the start (positions modulo [`RING`]).
    head: u64,
    tail: u64,
    /// Per send: its submission and the head behind its entries.
    held: std::collections::VecDeque<(u64, u64)>,
}

// SAFETY: the mapped pointer is only used under the [`STATE`] lock.
unsafe impl Send for Scatter {}

static STATE: Mutex<Option<Option<Scatter>>> = Mutex::new(None);

/// Whether the fed heap's copies go as the pass (`LARP_HEAP_SCATTER`).
pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = larp_core::switch::on("LARP_HEAP_SCATTER");
        tracing::info!(on, "perf: the fed heap's copies as one compute pass on the graphics queue (LARP_HEAP_SCATTER, off unless set)");
        on
    })
}

/// The pass's root signature (2 constants, the table, the source, the destination) and pipeline.
fn make_pass(device: &ID3D12Device) -> windows::core::Result<(ID3D12RootSignature, ID3D12PipelineState)> {
    use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
    use windows::Win32::Graphics::Direct3D::ID3DBlob;
    let mut code: Option<ID3DBlob> = None;
    let mut errors: Option<ID3DBlob> = None;
    // SAFETY: the source and names live through the call; the out pointers are ours.
    let compiled = unsafe {
        D3DCompile(
            SCATTER.as_ptr().cast(),
            SCATTER.len(),
            windows::core::s!("heap scatter"),
            None,
            None,
            windows::core::s!("main"),
            windows::core::s!("cs_5_1"),
            0,
            0,
            &mut code,
            Some(&mut errors),
        )
    };
    if let Err(e) = compiled {
        if let Some(errors) = errors {
            // SAFETY: the blob's own bytes.
            let text = unsafe {
                std::slice::from_raw_parts(errors.GetBufferPointer().cast::<u8>(), errors.GetBufferSize())
            };
            tracing::warn!("heap scatter: its shader did not compile: {}", String::from_utf8_lossy(text));
        }
        return Err(e);
    }
    let code = code.ok_or_else(windows::core::Error::empty)?;
    let root = root_signature_from_params(
        device,
        &[
            root_param_constants(0, 2),
            root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_SRV, 0),
            root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_SRV, 1),
            root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, 0),
        ],
    )?;
    // SAFETY: the blob's own bytes; a live root signature.
    let pso: ID3D12PipelineState = unsafe {
        let bytes = std::slice::from_raw_parts(code.GetBufferPointer().cast::<u8>(), code.GetBufferSize());
        device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::transmute_copy(&root),
            CS: D3D12_SHADER_BYTECODE { pShaderBytecode: bytes.as_ptr().cast(), BytecodeLength: bytes.len() },
            ..Default::default()
        })?
    };
    Ok((root, pso))
}

impl Scatter {
    fn make(host: &Host) -> windows::core::Result<Scatter> {
        let (root, pso) = make_pass(&host.device)?;
        let (ring, ring_data) = host.upload_buffer(Pool::Upload, RING).ok_or_else(windows::core::Error::empty)?;
        name(&ring, || "the fed heap's copy table".into());
        // SAFETY: a live buffer.
        let ring_gpu = unsafe { ring.GetGPUVirtualAddress() };
        Ok(Scatter { root, pso, _ring: ring, ring_gpu, ring_data, head: 0, tail: 0, held: Default::default() })
    }

    /// `bytes` contiguous bytes of the ring, as an offset into it; `None` if they are not free.
    fn take(&mut self, bytes: u64) -> Option<u64> {
        let finished = FINISHED.load(Ordering::Acquire);
        while let Some(&(number, end)) = self.held.front() {
            if number > finished {
                break;
            }
            self.tail = end;
            self.held.pop_front();
        }
        if bytes > RING {
            return None;
        }
        let at = self.head % RING;
        let skip = if at + bytes > RING { RING - at } else { 0 };
        if self.head + skip + bytes - self.tail > RING {
            return None;
        }
        self.head += skip;
        let offset = self.head % RING;
        self.head += bytes;
        Some(offset)
    }
}

impl Host {
    /// The fed heap's copies among `copies` as the pass on the graphics queue, ahead of
    /// submission `number`'s lists. Returns the copies left for the copy queue: all of them where
    /// the pass did not take them.
    pub(super) fn heap_scatter(&self, number: u64, copies: &[CopyRef<'_>]) -> Vec<usize> {
        let all = || (0..copies.len()).collect::<Vec<usize>>();
        let heap: Vec<usize> = (0..copies.len())
            .filter(|&i| matches!(copies[i].class, CopyClass::Heap))
            .collect();
        if heap.is_empty() {
            return all();
        }
        let fits = |c: &CopyRef<'_>| {
            c.len > 0
                && c.at.checked_add(c.len).is_some_and(|e| e <= u64::from(u32::MAX))
                && c.offset.checked_add(c.len).is_some_and(|e| e <= u64::from(u32::MAX))
        };
        if !heap.iter().all(|&i| fits(&copies[i])) {
            return all();
        }
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let scatter = state.get_or_insert_with(|| match Scatter::make(self) {
            Ok(s) => {
                tracing::info!("heap scatter: the fed heap's copies go as one compute pass on the graphics queue");
                Some(s)
            }
            Err(e) => {
                tracing::warn!(error = %e, "heap scatter: off; the pass could not be made");
                None
            }
        });
        let Some(scatter) = scatter.as_mut() else {
            return all();
        };
        // The copy queue's runs over the heap's copies (a copy all of whose bytes a later one
        // writes is left out).
        let runs = copy_runs_core(heap.len(), |k| {
            let c = &copies[heap[k]];
            (c.to.as_raw() as usize, c.at, c.len)
        });
        let small: usize = runs.iter().flatten().filter(|&&k| copies[heap[k]].len <= LARGE).count();
        let Some(table_at) = scatter.take(small as u64 * 16) else {
            return all();
        };
        let Some((lease, list)) = self.small_list() else {
            return all();
        };
        crate::cardzones::layer(&list, true, "layer: the fed heap's copies (one pass)");
        let uav = D3D12_RESOURCE_BARRIER { Type: D3D12_RESOURCE_BARRIER_TYPE_UAV, ..Default::default() };
        let mut entry = 0usize;
        let mut bytes = 0u64;
        // SAFETY: the list is open on this thread; the ring is mapped and its range ours until
        // submission `number` has finished; the buffers are live (the caller keeps them until then).
        let sent = unsafe {
            (|| -> windows::core::Result<()> {
                let table = scatter.ring_data.add(table_at as usize).cast::<[u32; 4]>();
                list.SetComputeRootSignature(&scatter.root);
                list.SetPipelineState(&scatter.pso);
                list.SetComputeRootShaderResourceView(1, scatter.ring_gpu + table_at);
                for (r, run) in runs.iter().enumerate() {
                    // Between runs: the run before (a byte two runs write is the later run's).
                    // None ahead of the first: the copies write no byte a list sent before reads
                    // or writes (`crate::heapfeed`), and the barrier behind the last pass sent
                    // orders this one after it; a barrier here would hold the pass until all the
                    // work sent before had drained.
                    if r > 0 {
                        list.ResourceBarrier(&[uav.clone()]);
                    }
                    // By source buffer, then destination: one dispatch per stretch of one pair.
                    let mut order: Vec<usize> = run.iter().copied().filter(|&k| copies[heap[k]].len <= LARGE).collect();
                    order.sort_by_key(|&k| {
                        let c = &copies[heap[k]];
                        (c.from.as_raw() as usize, c.to.as_raw() as usize, c.at)
                    });
                    let mut s = 0;
                    while s < order.len() {
                        let c0 = &copies[heap[order[s]]];
                        let mut e = s;
                        while e < order.len() && e - s < MOST_GROUPS {
                            let c = &copies[heap[order[e]]];
                            if c.from.as_raw() != c0.from.as_raw() || c.to.as_raw() != c0.to.as_raw() {
                                break;
                            }
                            *table.add(entry + (e - s)) = [c.at as u32, c.offset as u32, c.len as u32, 0];
                            bytes += c.len;
                            e += 1;
                        }
                        list.SetComputeRoot32BitConstants(0, 2, [entry as u32, 0].as_ptr().cast(), 0);
                        list.SetComputeRootShaderResourceView(2, c0.from.GetGPUVirtualAddress());
                        list.SetComputeRootUnorderedAccessView(3, c0.to.GetGPUVirtualAddress());
                        list.Dispatch((e - s) as u32, 1, 1);
                        entry += e - s;
                        s = e;
                    }
                    // The run's large copies, after its dispatches.
                    let large: Vec<usize> = run.iter().copied().filter(|&k| copies[heap[k]].len > LARGE).collect();
                    if !large.is_empty() {
                        list.ResourceBarrier(&[uav.clone()]);
                        for k in large {
                            let c = &copies[heap[k]];
                            list.CopyBufferRegion(c.to, c.at, c.from, c.offset, c.len);
                            bytes += c.len;
                        }
                    }
                }
                // What the lists behind read.
                list.ResourceBarrier(&[uav.clone()]);
                crate::cardzones::layer_close(&list);
                crate::submitzones::host(|| -> windows::core::Result<()> {
                    list.Close()?;
                    self.queues[crate::queues::GRAPHICS].ExecuteCommandLists(&[Some(list.cast()?)]);
                    Ok(())
                })
            })()
        };
        if let Err(e) = sent {
            fail(format_args!("the fed heap's copies could not be sent as one pass ({e})"));
        }
        scatter.held.push_back((number, scatter.head));
        drop(state);
        self.sends_made.store(true, Ordering::Relaxed);
        self.card_sent(crate::queues::GRAPHICS);
        keep_small(number, (lease, list), Vec::new());
        COPY_COUNTS[2 * CopyClass::Heap as usize].fetch_add(heap.len() as u64, Ordering::Relaxed);
        COPY_COUNTS[2 * CopyClass::Heap as usize + 1].fetch_add(bytes, Ordering::Relaxed);
        (0..copies.len()).filter(|&i| !matches!(copies[i].class, CopyClass::Heap)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};

    /// A D3D12 device on the NVIDIA card, else on the first adapter that has one.
    fn device() -> Option<ID3D12Device> {
        // SAFETY: plain DXGI and D3D12 calls with out pointers of ours.
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            let mut chosen = None;
            for i in 0.. {
                let Ok(adapter) = factory.EnumAdapters1(i) else { break };
                let desc = adapter.GetDesc1().ok()?;
                let mut d: Option<ID3D12Device> = None;
                if D3D12CreateDevice(&adapter, windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0, &mut d).is_ok() {
                    if desc.VendorId == 0x10DE {
                        return d;
                    }
                    chosen = chosen.or(d);
                }
            }
            chosen
        }
    }

    fn buffer(device: &ID3D12Device, kind: D3D12_HEAP_TYPE, size: u64, flags: D3D12_RESOURCE_FLAGS, state: D3D12_RESOURCE_STATES) -> ID3D12Resource {
        let mut r: Option<ID3D12Resource> = None;
        // SAFETY: plain creation.
        unsafe {
            device
                .CreateCommittedResource(
                    &D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() },
                    D3D12_HEAP_FLAG_NONE,
                    &D3D12_RESOURCE_DESC {
                        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                        Width: size,
                        Height: 1,
                        DepthOrArraySize: 1,
                        MipLevels: 1,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                        Flags: flags,
                        ..Default::default()
                    },
                    state,
                    None,
                    &mut r,
                )
                .unwrap();
        }
        r.unwrap()
    }

    fn mapped(r: &ID3D12Resource) -> *mut u8 {
        let mut p = std::ptr::null_mut();
        // SAFETY: an upload or readback buffer, mapped whole.
        unsafe { r.Map(0, None, Some(&mut p)).unwrap() };
        p.cast()
    }

    /// The pass against the bytes a `CopyBufferRegion` of each range would leave: ranges of any
    /// alignment and length, from 1 byte to 20 KB, side by side in shared dwords and apart, over a
    /// destination of other bytes that must stay as they were.
    #[test]
    #[ignore = "requires a D3D12 device"]
    fn scatter_writes_the_bytes_copies_would() {
        let Some(device) = device() else {
            eprintln!("skipped: no D3D12 device");
            return;
        };
        const SIZE: u64 = 4 << 20;
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut rand = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let init: Vec<u8> = (0..SIZE).map(|_| rand() as u8).collect();
        let source: Vec<u8> = (0..SIZE).map(|_| rand() as u8).collect();
        // Disjoint ranges in ascending order, from anywhere in the source.
        let mut ranges = Vec::new();
        let mut at = rand() % 7;
        while ranges.len() < 20_000 {
            let len = match rand() % 4 {
                0 => 1 + rand() % 3,
                1 => 1 + rand() % 64,
                2 => 1 + rand() % 4096,
                _ => 1 + rand() % 20_000,
            };
            if at + len > SIZE {
                break;
            }
            let offset = rand() % (SIZE - len);
            ranges.push((at as u32, offset as u32, len as u32, 0u32));
            // Next: in the same dword, just behind, or further.
            at += len + match rand() % 3 {
                0 => 0,
                1 => rand() % 4,
                _ => rand() % 5000,
            };
        }
        let mut expected = init.clone();
        for &(a, o, l, _) in &ranges {
            let (a, o, l) = (a as usize, o as usize, l as usize);
            expected[a..a + l].copy_from_slice(&source[o..o + l]);
        }
        let (root, pso) = make_pass(&device).unwrap();
        let up_init = buffer(&device, D3D12_HEAP_TYPE_UPLOAD, SIZE, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_GENERIC_READ);
        let up_src = buffer(&device, D3D12_HEAP_TYPE_UPLOAD, SIZE, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_GENERIC_READ);
        let table_bytes = (ranges.len() * 16) as u64;
        let up_table = buffer(&device, D3D12_HEAP_TYPE_UPLOAD, table_bytes, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_GENERIC_READ);
        let dst = buffer(&device, D3D12_HEAP_TYPE_DEFAULT, SIZE, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COMMON);
        let back = buffer(&device, D3D12_HEAP_TYPE_READBACK, SIZE, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST);
        // SAFETY: mapped buffers of these sizes; the lists and queue are ours; the fence wait
        // ends before anything is read back.
        unsafe {
            std::ptr::copy_nonoverlapping(init.as_ptr(), mapped(&up_init), init.len());
            std::ptr::copy_nonoverlapping(source.as_ptr(), mapped(&up_src), source.len());
            std::ptr::copy_nonoverlapping(ranges.as_ptr().cast::<u8>(), mapped(&up_table), table_bytes as usize);
            let queue: ID3D12CommandQueue = device
                .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() })
                .unwrap();
            let alloc: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &alloc, None).unwrap();
            let uav = D3D12_RESOURCE_BARRIER { Type: D3D12_RESOURCE_BARRIER_TYPE_UAV, ..Default::default() };
            list.CopyBufferRegion(&dst, 0, &up_init, 0, SIZE);
            list.ResourceBarrier(&[uav.clone()]);
            list.SetComputeRootSignature(&root);
            list.SetPipelineState(&pso);
            list.SetComputeRootShaderResourceView(1, up_table.GetGPUVirtualAddress());
            list.SetComputeRootShaderResourceView(2, up_src.GetGPUVirtualAddress());
            list.SetComputeRootUnorderedAccessView(3, dst.GetGPUVirtualAddress());
            let mut first = 0usize;
            while first < ranges.len() {
                let n = (ranges.len() - first).min(MOST_GROUPS);
                list.SetComputeRoot32BitConstants(0, 2, [first as u32, 0].as_ptr().cast(), 0);
                list.Dispatch(n as u32, 1, 1);
                first += n;
            }
            list.ResourceBarrier(&[uav.clone()]);
            list.CopyBufferRegion(&back, 0, &dst, 0, SIZE);
            list.Close().unwrap();
            queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            queue.Signal(&fence, 1).unwrap();
            while fence.GetCompletedValue() < 1 {
                std::thread::yield_now();
            }
            let got = std::slice::from_raw_parts(mapped(&back), SIZE as usize);
            let bad = got.iter().zip(&expected).position(|(g, e)| g != e);
            assert_eq!(bad, None, "first differing byte (of {} ranges)", ranges.len());
            eprintln!("{} ranges, {} bytes, all equal", ranges.len(), ranges.iter().map(|r| r.2 as u64).sum::<u64>());
        }
    }
}
