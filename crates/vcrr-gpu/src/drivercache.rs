//! Trims cold NVIDIA DXCache mappings from the Windows working set.
//!
//! Ported from VODKA v0.7.2 (`larp-gpu/src/drivercache.rs`, GPL-3.0), which
//! checks for cold NVIDIA driver cache pages after bursts of pipeline
//! compilation during gameplay and at startup when RAM is low. The NVIDIA
//! driver maps its shader cache files (`...\NVIDIA\DXCache\*.nvph`) into the
//! process, often several GB of them, and the pages it read stay in the
//! working set: on a PC with 16 GB of RAM that crowds out the title. Taking
//! them out of the working set (`VirtualUnlock` on unlocked pages) leaves
//! them on the standby list and the files on disk: the driver's next read of
//! one faults it back in from memory or the file, nothing is lost.
//!
//! Here always on for native NVIDIA (never under Wine or on other GPUs), on
//! VODKA's automatic schedule, with no switch: a look a minute for the
//! first five minutes, the first one earlier if physical RAM runs low twice
//! in a row; then a look after each burst of pipelines made without a
//! cached blob (debounced, at most one every five seconds). The thread runs
//! at idle priority and never takes a lock the pipeline workers or the
//! title hold.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Once, OnceLock};
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Memory::WIN32_MEMORY_REGION_INFORMATION;

/// Scheduled looks, independent of uncached pipeline notifications.
const LOOKS: u32 = 5;
/// Between scheduled looks.
const EVERY: Duration = Duration::from_secs(60);
/// Between samples of physical RAM while a scheduled look is waited for.
const STEP: Duration = Duration::from_secs(1);
/// Physical RAM available under this is low: two such samples in a row
/// bring the first look forward. The same 2 GiB VODKA's spare-heap sweep
/// takes as RAM pressure (JamesCicada's #1675).
const LOW_RAM: u64 = 2 << 30;
const PIECE: usize = 64 << 20;
const PAGE: usize = 4096;

// The worker is published only on native NVIDIA. A warm startup can leave
// DXCache unmapped until the first in-world compilation.
static WORKER: OnceLock<std::thread::Thread> = OnceLock::new();
static PENDING: AtomicBool = AtomicBool::new(false);

fn request_check(pending: &AtomicBool) -> bool {
    !pending.swap(true, Ordering::Relaxed)
}

/// A pipeline was made without a cached blob (`crate::pipeline::blobs`):
/// the driver compiled it and may have mapped new cache pages. Wakes the
/// worker once per burst; never blocks.
pub(crate) fn uncached_pipeline_created() {
    if let Some(worker) = WORKER.get()
        && request_check(&PENDING)
    {
        worker.unpark();
    }
}

// Coalesce a burst from its first completion, without letting continuous
// compilation push the deadline back. A completion during a scan requests
// one more pass after the cooldown. Only the idle worker owns this timer.
#[derive(Default)]
struct BurstTimer {
    due: Option<Instant>,
    allowed: Option<Instant>,
}

impl BurstTimer {
    const DEBOUNCE: Duration = Duration::from_millis(150);
    const COOLDOWN: Duration = Duration::from_secs(5);

    fn delay(&mut self, now: Instant, pending: bool) -> Option<Duration> {
        if !pending {
            return None;
        }
        let due = *self.due.get_or_insert_with(|| {
            let first = now + Self::DEBOUNCE;
            self.allowed.map_or(first, |allowed| allowed.max(first))
        });
        Some(due.saturating_duration_since(now))
    }

    fn completed(&mut self, now: Instant) {
        self.due = None;
        self.allowed = Some(now + Self::COOLDOWN);
    }

    // A burst's pass neither consumes a scheduled look nor restarts the
    // RAM sample interval. After the last look, park until notified.
    fn wait(&mut self, until: Option<Instant>, mut inspect: impl FnMut()) {
        loop {
            let now = Instant::now();
            if until.is_some_and(|end| now >= end) {
                return;
            }
            let delay = self.delay(now, PENDING.load(Ordering::Relaxed));
            if delay == Some(Duration::ZERO) {
                PENDING.store(false, Ordering::Relaxed);
                inspect();
                self.completed(Instant::now());
                continue;
            }
            match (delay, until.map(|end| end - now)) {
                (Some(a), Some(b)) => std::thread::park_timeout(a.min(b)),
                (Some(dt), None) | (None, Some(dt)) => std::thread::park_timeout(dt),
                (None, None) => std::thread::park(),
            }
        }
    }
}

/// Whether the trimmer runs: the host's GPU is NVIDIA's, natively.
fn wanted(nvidia: bool, wine: bool) -> bool {
    nvidia && !wine
}

/// Physical RAM available is low ([`LOW_RAM`]); no reading is not low.
fn low_ram(available: Option<u64>) -> bool {
    available.is_some_and(|a| a < LOW_RAM)
}

// A large mapped DXCache can consume physical RAM before a normal check.
// Pull one check forward after two consecutive low samples. Commit
// pressure alone cannot be addressed by trimming file-backed pages.
fn wait_for_pressure(
    mut remaining: Duration,
    step: Duration,
    mut sleep: impl FnMut(Duration),
    mut sample: impl FnMut() -> bool,
) -> bool {
    let mut low = false;
    while remaining > step {
        sleep(step);
        remaining -= step;
        let now = sample();
        if low && now {
            return true;
        }
        low = now;
    }
    sleep(remaining);
    false
}

/// Whether a mapped file is the driver's shader cache, by its path as the
/// system gives it (`\Device\HarddiskVolumeN\...\NVIDIA\DXCache\x.nvph`).
fn is_driver_cache(path: &str) -> bool {
    path.to_ascii_lowercase().contains("\\nvidia\\dxcache\\")
}

/// Starts the trimmer once, on native NVIDIA only (called from the host's
/// once-a-second sweep, after the device has said whose GPU it is).
pub(crate) fn start() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        if !wanted(vcrr_shader::emit::host_nvidia(), crate::host::on_wine()) {
            return;
        }
        match std::thread::Builder::new().name("vcrr-driver-cache".into()).spawn(run) {
            Ok(handle) => {
                let _ = WORKER.set(handle.thread().clone());
            }
            Err(error) => tracing::warn!(%error, "could not start the driver cache trimmer"),
        }
    });
}

#[derive(Clone, PartialEq, Eq)]
struct CacheView {
    base: usize,
    len: usize,
    path: String,
}

fn run() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_IDLE};
    // SAFETY: sets the priority of this background maintenance worker to IDLE
    // so VirtualQuery / VirtualUnlock address-space walks never preempt title
    // or D3D12 threads.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_IDLE);
    }
    let mut done: Vec<CacheView> = Vec::new();
    let mut inspect = |look: Option<u32>| {
        let t0 = Instant::now();
        let views = find();
        done.retain(|view| views.contains(view));
        let mapped: u64 = views.iter().map(|v| v.len as u64).sum();
        let fresh: Vec<_> = views.iter().filter(|v| !done.contains(v)).cloned().collect();
        let mut skipped = 0;
        for view in &fresh {
            let missed = take_out(view);
            skipped += missed;
            if missed == 0 {
                done.push(view.clone());
            }
        }
        let mb = |b: u64| b >> 20;
        match look {
            None if fresh.is_empty() => {}
            None => tracing::info!(
                mapped_mb = mb(mapped),
                new_views = fresh.len(),
                skipped,
                elapsed_ms = t0.elapsed().as_millis(),
                "driver shader cache: trimmed new views from the working set after pipelines made without a cached blob"
            ),
            Some(look) => tracing::info!(
                "driver shader cache, look {look} of {LOOKS}: {} views of {} MB mapped; new views {} {}; pieces \
                 skipped as the range was no longer that view {} (must be 0); {} ms",
                views.len(),
                mb(mapped),
                fresh.len(),
                if fresh.is_empty() { "(already trimmed)" } else { "trimmed from the working set" },
                skipped,
                t0.elapsed().as_millis(),
            ),
        }
    };
    let mut bursts = BurstTimer::default();
    // The first look only can come early, under sustained RAM pressure
    // while the title starts (VODKA's automatic schedule).
    let mut early_allowed = true;
    for look in 1..=LOOKS {
        let mut sleep = |dt| bursts.wait(Some(Instant::now() + dt), || inspect(None));
        let early = if early_allowed {
            wait_for_pressure(EVERY, STEP, &mut sleep, || low_ram(crate::host::available_physical_ram()))
        } else {
            sleep(EVERY);
            false
        };
        if early {
            tracing::info!(look, "driver shader cache: checking early under sustained low physical RAM");
        }
        inspect(Some(look));
        early_allowed = false;
    }
    bursts.wait(None, || inspect(None));
}

fn query(at: usize) -> Option<windows_sys::Win32::System::Memory::MEMORY_BASIC_INFORMATION> {
    use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
    // SAFETY: plain data filled in by the query.
    let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: a valid out pointer of the right size.
    (unsafe { VirtualQuery(at as *const _, &mut m, size_of_val(&m)) } != 0).then_some(m)
}

fn mapped_path(at: usize) -> Option<String> {
    use windows_sys::Win32::System::ProcessStatus::K32GetMappedFileNameW;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut name = [0u16; 1024];
    // SAFETY: queries a mapping in this process and writes at most name.len() words.
    let n = unsafe { K32GetMappedFileNameW(GetCurrentProcess(), at as *const _, name.as_mut_ptr(), name.len() as u32) };
    (n > 0 && (n as usize) < name.len()).then(|| String::from_utf16_lossy(&name[..n as usize]))
}

/// Query the whole allocation containing `at`, even across protection changes.
/// Cache only the API address. The mapping can change between pieces.
fn allocation_info(at: usize) -> Option<WIN32_MEMORY_REGION_INFORMATION> {
    use std::ffi::c_void;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    use windows_sys::Win32::System::Memory::MemoryRegionInfo;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    type Query = unsafe extern "system" fn(*mut c_void, *const c_void, i32, *mut c_void, usize, *mut usize) -> i32;
    static API: OnceLock<Option<Query>> = OnceLock::new();
    let query = API.get_or_init(|| {
        if crate::host::on_wine() {
            return None;
        }
        // SAFETY: the memory API set resolves to an already loaded system
        // module. The signature matches QueryVirtualMemoryInformation.
        unsafe {
            let module = GetModuleHandleA(c"api-ms-win-core-memory-l1-1-4.dll".as_ptr().cast());
            if module.is_null() {
                return None;
            }
            let proc = GetProcAddress(module, c"QueryVirtualMemoryInformation".as_ptr().cast())?;
            Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Query>(proc))
        }
    });
    let query = query.as_ref()?;

    let mut info = WIN32_MEMORY_REGION_INFORMATION::default();
    // SAFETY: the query inspects our own address space and fills the
    // supplied structure. The allocation can disappear between queries.
    let ok = unsafe {
        query(
            GetCurrentProcess(),
            at as *const _,
            MemoryRegionInfo,
            std::ptr::from_mut(&mut info).cast(),
            size_of_val(&info),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(info)
}

fn allocation_end(base: usize, from: usize) -> Option<usize> {
    let info = allocation_info(base)?;
    let end = base.checked_add(info.RegionSize)?;
    (info.AllocationBase as usize == base && end >= from && end.is_multiple_of(PAGE)).then_some(end)
}

/// Skip the allocation in one query where possible, falling back to
/// galloping and binary search with `VirtualQuery` from `from`: no walk of
/// the tens of thousands of sub-regions inside fragmented private arenas or
/// multi-GB DXCache views.
fn skip_allocation(alloc_base: usize, from: usize) -> usize {
    allocation_end(alloc_base, from).unwrap_or_else(|| walk_allocation(alloc_base, from))
}

fn walk_allocation(alloc_base: usize, from: usize) -> usize {
    let mut lo = from;
    let mut step = 64usize << 10; // start at 64 KiB
    let mut hi: Option<usize> = None;
    while let Some(probe) = lo.checked_add(step) {
        if let Some(m) = query(probe)
            && m.AllocationBase as usize == alloc_base
        {
            lo = (m.BaseAddress as usize).saturating_add(m.RegionSize);
            step = step.saturating_mul(2).min(1usize << 30);
        } else {
            hi = Some(probe);
            break;
        }
    }
    let Some(mut hi) = hi else {
        return lo;
    };
    while lo < hi {
        let mid = lo + ((hi - lo) / 2);
        let aligned = mid & !(PAGE - 1);
        if aligned <= lo {
            if let Some(m) = query(lo)
                && m.AllocationBase as usize == alloc_base
            {
                lo = (m.BaseAddress as usize).saturating_add(m.RegionSize);
            }
            break;
        }
        if let Some(m) = query(aligned)
            && m.AllocationBase as usize == alloc_base
        {
            lo = (m.BaseAddress as usize).saturating_add(m.RegionSize);
        } else {
            hi = aligned;
        }
    }
    lo
}

// memoryapi.h: MappedDataFile is the second bit, independent of other attributes.
const MAPPED_DATA_FILE: u32 = 1 << 1;

/// At an allocation boundary the region query gives its complete extent
/// without first walking the page table of a potentially multi-GiB region.
/// A hole, an interior address after a concurrent remap, or unavailable
/// metadata goes through the VirtualQuery walk.
fn allocation_span(at: usize, info: &WIN32_MEMORY_REGION_INFORMATION) -> Option<(usize, bool)> {
    let end = at.checked_add(info.RegionSize)?;
    if at == 0 || info.AllocationBase as usize != at || end <= at || !end.is_multiple_of(PAGE) {
        return None;
    }
    // SAFETY: the query initializes this union. All bit patterns are valid u32s.
    let flags = unsafe { info.Anonymous.Flags };
    Some((end, flags & MAPPED_DATA_FILE != 0))
}

fn scan_region(at: usize) -> Option<(usize, bool)> {
    use windows_sys::Win32::System::Memory::MEM_MAPPED;
    if let Some(span) = allocation_info(at).and_then(|info| allocation_span(at, &info)) {
        return Some(span);
    }
    let m = query(at)?;
    let base = m.BaseAddress as usize;
    let alloc = m.AllocationBase as usize;
    let next = base.checked_add(m.RegionSize)?;
    if alloc == 0 {
        return Some((next, false));
    }
    if m.Type == MEM_MAPPED && alloc == base && base == at {
        let len = view_len(base);
        return if len == 0 { Some((next, false)) } else { Some((base.checked_add(len)?, true)) };
    }
    Some((skip_allocation(alloc, next), false))
}

/// The views of the driver's shader cache in the process.
fn find() -> Vec<CacheView> {
    const MIN_CACHE_REGION: usize = 4 << 20;
    let mut views = Vec::new();
    let mut at = 0usize;
    let mut steps = 0u32;
    while let Some((end, file)) = scan_region(at) {
        if end <= at {
            break;
        }
        let len = end - at;
        if file
            && len >= MIN_CACHE_REGION
            && let Some(path) = mapped_path(at).filter(|p| is_driver_cache(p))
        {
            views.push(CacheView { base: at, len, path });
        }
        at = end;
        steps = steps.wrapping_add(1);
        if steps.is_multiple_of(128) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    views
}

/// The length of the view at `base`: its regions while they share it as
/// their allocation base ([`skip_allocation`]).
fn view_len(base: usize) -> usize {
    let Some(m) = query(base) else {
        return 0;
    };
    if m.AllocationBase as usize != base {
        return 0;
    }
    let end = skip_allocation(base, (m.BaseAddress as usize).saturating_add(m.RegionSize));
    end.saturating_sub(base)
}

/// A single allocation snapshot must cover both endpoints of `[at, last]`.
fn covers_piece(view: &CacheView, at: usize, last: usize, info: &WIN32_MEMORY_REGION_INFORMATION) -> bool {
    // SAFETY: the query initialized the union; all bit patterns are valid u32s.
    let flags = unsafe { info.Anonymous.Flags };
    flags & MAPPED_DATA_FILE != 0
        && info.AllocationBase as usize == view.base
        && info.RegionSize == view.len
        && view.base <= at
        && at <= last
        && view.base.checked_add(info.RegionSize).is_some_and(|end| last < end)
}

fn still_view(view: &CacheView, at: usize, last: usize) -> bool {
    // VirtualQuery can scan the whole remaining run of identical pages
    // at each endpoint, repeatedly walking the tail of a multi-GiB view.
    if let Some(info) = allocation_info(at) {
        return covers_piece(view, at, last, &info);
    }
    // Wine, older Windows, or a failed query. Never retry a known mismatch.
    [at, last].into_iter().all(|addr| {
        query(addr).is_some_and(|m| {
            m.Type == windows_sys::Win32::System::Memory::MEM_MAPPED && m.AllocationBase as usize == view.base
        })
    })
}

/// Takes `[base, base + len)` out of the working set, [`PIECE`] bytes at a
/// time with 2 ms between, each piece only while the range is still that
/// view. Returns the pieces skipped (must be 0).
fn take_out(view: &CacheView) -> u64 {
    use windows_sys::Win32::System::Memory::VirtualUnlock;
    let mut at = view.base;
    let Some(end) = view.base.checked_add(view.len) else {
        return view.len.div_ceil(PIECE) as u64;
    };
    let mut skipped = 0;
    while at < end {
        let n = PIECE.min(end - at);
        if !still_view(view, at, at + n - 1) || mapped_path(at).as_deref() != Some(view.path.as_str()) {
            skipped += (end - at).div_ceil(PIECE) as u64;
            break;
        }
        // SAFETY: a view of the process's own, checked just above; on memory
        // that is not locked the call fails with ERROR_NOT_LOCKED and has
        // taken the pages out of the working set.
        unsafe { VirtualUnlock(at as *const _, n) };
        at += n;
        std::thread::sleep(Duration::from_millis(2));
    }
    skipped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_native_nvidia_runs_the_trimmer() {
        assert!(wanted(true, false));
        assert!(!wanted(false, false));
        assert!(!wanted(true, true));
        assert!(!wanted(false, true));
    }

    #[test]
    fn uncached_completions_wake_once_per_burst() {
        let pending = AtomicBool::new(false);
        assert!(request_check(&pending));
        for _ in 0..100 {
            assert!(!request_check(&pending));
        }
        // The worker clears the request before it scans, so a completion
        // during a slow scan can still request another pass.
        pending.store(false, Ordering::Relaxed);
        assert!(request_check(&pending));
    }

    #[test]
    fn uncached_bursts_have_a_fixed_deadline_and_a_trailing_check() {
        let mut timer = BurstTimer::default();
        let start = Instant::now();
        let first = start + BurstTimer::DEBOUNCE;
        assert_eq!(timer.delay(start, false), None);
        assert_eq!(timer.delay(start, true), Some(BurstTimer::DEBOUNCE));
        // A RAM sample or scheduled look may interrupt the debounce.
        let midway = start + BurstTimer::DEBOUNCE / 2;
        assert_eq!(timer.delay(midway, true), Some(first - midway));
        assert_eq!(timer.delay(first, true), Some(Duration::ZERO));
        let finish = first + Duration::from_secs(1);
        timer.completed(finish);
        assert_eq!(timer.delay(finish, true), Some(BurstTimer::COOLDOWN));
        let next = finish + BurstTimer::COOLDOWN;
        assert_eq!(timer.delay(next, true), Some(Duration::ZERO));
        timer.completed(next);
        assert_eq!(timer.delay(next, false), None);
        assert_eq!(timer.delay(next + Duration::from_secs(600), true), Some(BurstTimer::DEBOUNCE));
    }

    #[test]
    fn the_first_look_advances_only_on_consecutive_low_ram() {
        let gib = 1u64 << 30;
        let run = |samples: &[Option<u64>]| {
            let mut samples = samples.iter().copied();
            let mut elapsed = Duration::ZERO;
            let early = wait_for_pressure(EVERY, STEP, |dt| elapsed += dt, || low_ram(samples.next().flatten()));
            (early, elapsed.as_secs())
        };
        assert_eq!(run(&[]), (false, 60));
        assert_eq!(run(&[Some(gib), None, Some(gib)]), (false, 60));
        assert_eq!(run(&[Some(4 * gib), Some(LOW_RAM), Some(gib)]), (false, 60));
        assert_eq!(run(&[None, Some(gib), Some(LOW_RAM - 1)]), (true, 3));
        assert_eq!(run(&[Some(gib), Some(8 * gib), Some(gib), Some(gib)]), (true, 4));
    }

    #[test]
    fn skips_a_partly_committed_reservation_without_crossing_its_end() {
        use windows_sys::Win32::System::Memory::{
            MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
        };

        let size = 32 * PAGE;
        // SAFETY: reserve private pages and commit only the first one.
        let ptr = unsafe { VirtualAlloc(std::ptr::null_mut(), size, MEM_RESERVE, PAGE_READWRITE) };
        assert!(!ptr.is_null());
        let base = ptr as usize;
        // SAFETY: the first page lies in our reservation.
        let committed = unsafe { VirtualAlloc(ptr, PAGE, MEM_COMMIT, PAGE_READWRITE) };
        let from = base + PAGE;
        let direct = allocation_end(base, from);
        let walked = walk_allocation(base, from);
        let skipped = skip_allocation(base, from);
        let scanned = scan_region(base);
        let interior = allocation_end(from, from + PAGE);
        let too_short = allocation_end(base, base + size + PAGE);
        let private = CacheView { base, len: size, path: String::new() };
        let mistaken_for_file = still_view(&private, from, base + size - 1);
        // SAFETY: release the whole reservation by its original base.
        unsafe { VirtualFree(ptr, 0, MEM_RELEASE) };
        assert_eq!(committed, ptr);
        assert_eq!(walked, base + size);
        assert_eq!(skipped, walked);
        assert_eq!(scanned, Some((walked, false)));
        assert!(direct.is_none_or(|end| end == walked));
        assert_eq!(interior, None);
        assert_eq!(too_short, None);
        assert!(!mistaken_for_file);
    }

    #[test]
    fn interior_query_recognizes_a_real_read_only_data_view() {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, FILE_MAP_READ, MapViewOfFile, PAGE_READONLY, UnmapViewOfFile,
        };

        // A separate data view of the first four pages of this test binary.
        // Nothing is trimmed and no driver cache is inspected.
        let file = std::fs::File::open(std::env::current_exe().unwrap()).unwrap();
        let len = PAGE * 4;
        // SAFETY: the file stays open through creation, and the mapped view
        // holds a reference to the mapping after the handle is closed.
        let mapped = unsafe {
            let handle =
                CreateFileMappingW(file.as_raw_handle(), std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null());
            assert!(!handle.is_null());
            let mapped = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, len);
            CloseHandle(handle);
            mapped
        };
        let base = mapped.Value as usize;
        assert_ne!(base, 0);
        let view = CacheView { base, len, path: String::new() };
        let at = base + PAGE;
        let last = base + len - 1;
        let info = allocation_info(at);
        let span = scan_region(base);
        let valid = still_view(&view, at, last);
        // SAFETY: the test owns this view and no longer queries it.
        unsafe { UnmapViewOfFile(mapped) };
        assert!(valid);
        assert_eq!(span, Some((base + len, true)));
        if let Some(info) = info {
            assert!(covers_piece(&view, at, last, &info));
        }
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn checks_both_endpoints_and_identity_of_large_file_views() {
        // Synthetic metadata only. No large mapping or working-set changes.
        let base = 1usize << 36;
        let len = 16usize << 30;
        let end = base + len;
        let view = CacheView { base, len, path: String::new() };
        let mut info = WIN32_MEMORY_REGION_INFORMATION {
            AllocationBase: base as *mut _,
            RegionSize: len,
            ..Default::default()
        };
        info.Anonymous.Flags = 0b10; // MappedDataFile
        assert!(covers_piece(&view, base, end - 1, &info));
        info.Anonymous.Flags = 0b1000_0010; // Also carries an unrelated attribute.
        assert_eq!(allocation_span(base, &info), Some((end, true)));
        assert_eq!(allocation_span(base + PAGE, &info), None);
        let mut fake = info;
        fake.RegionSize = 0;
        assert_eq!(allocation_span(base, &fake), None);
        fake.RegionSize = usize::MAX;
        assert_eq!(allocation_span(base, &fake), None);
        fake.RegionSize = len;
        fake.Anonymous.Flags = 1;
        assert_eq!(allocation_span(base, &fake), Some((end, false)));
        assert_eq!(len / PIECE, 256);
        for at in (base..end).step_by(PIECE) {
            assert!(covers_piece(&view, at, at + PIECE - 1, &info));
        }
        assert!(covers_piece(&view, end - PAGE, end - 1, &info));
        assert!(!covers_piece(&view, base - PAGE, base, &info));
        assert!(!covers_piece(&view, end - PAGE, end, &info));
        assert!(!covers_piece(&view, end, end - 1, &info));

        // Even if the current piece still fits, a replacement is not this view.
        let at = base + PIECE;
        let last = at + PIECE - 1;
        info.AllocationBase = (base + PAGE) as *mut _;
        assert!(!covers_piece(&view, at, last, &info));
        info.AllocationBase = base as *mut _;
        for size in [len - PAGE, len + PAGE] {
            info.RegionSize = size;
            assert!(!covers_piece(&view, at, last, &info));
        }
        info.RegionSize = len;
        // Unknown, private, image, pagefile and physical mappings.
        for flags in [0, 1, 4, 8, 16] {
            info.Anonymous.Flags = flags;
            assert!(!covers_piece(&view, at, last, &info));
        }
    }

    #[test]
    fn skips_all_pieces_if_the_view_end_overflows() {
        let view = CacheView { base: usize::MAX - PAGE + 1, len: PIECE + PAGE, path: String::new() };
        assert_eq!(take_out(&view), 2);
    }

    #[test]
    fn names_the_driver_cache() {
        assert!(is_driver_cache(r"\Device\HarddiskVolume3\Users\x\AppData\Local\NVIDIA\DXCache\408da91c99a368bd.nvph"));
        assert!(is_driver_cache(r"\Device\HarddiskVolume3\Users\x\AppData\Local\NVIDIA\DxCache\0002a91c.nvph"));
        assert!(!is_driver_cache(r"\Device\HarddiskVolume3\Users\x\AppData\Local\D3DSCache\31ef\a.dxcache-shm"));
    }
}
