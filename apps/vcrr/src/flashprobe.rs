//! `VCRR_FLASHLIGHT_PROBE=1`: a diagnostic for a future flashlight-brightness option. Hooks four
//! functions of game_scarlett_master.exe 1.0.2.1 that test the title's `joaat("flashlight")`
//! (found by static inspection, 2026-12-12) and logs, every 2 s, each one's callers (return
//! addresses), calls, its first two arguments and, for the first three, the dword at +0x4ec of
//! the first (the state they read). Toggling the flashlight between Ctrl+F8 log marks shows
//! which of them follow it. Off (no hook placed at all) unless the switch is set.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use vcrr_loader::detour;

/// (image offset, prologue: whole instructions, no branches or RIP-relative operands)
const TARGETS: [(usize, &[u8]); 4] = [
    // push r15; push r14; push rsi (paired with joaat("binoculars"), reads [rcx+0x378], +0x4ec)
    (0x00c1_70c0, &[0x41, 0x57, 0x41, 0x56, 0x56]),
    (0x036a_b3e0, &[0x41, 0x57, 0x41, 0x56, 0x56]),
    // push r15; push r14; push r13
    (0x0573_a590, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55]),
    // push r15; push r14; push r12 (a large joaat switch)
    (0x0030_c4c0, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x54]),
];

static BASE: AtomicUsize = AtomicUsize::new(0);
static ORIG0: AtomicUsize = AtomicUsize::new(0);
static ORIG1: AtomicUsize = AtomicUsize::new(0);
static ORIG2: AtomicUsize = AtomicUsize::new(0);
static ORIG3: AtomicUsize = AtomicUsize::new(0);

/// By (target, caller): calls, last rcx, last rdx, last dword at rcx+0x4ec (u64::MAX: unread).
type Seen = HashMap<(u8, usize), (u64, usize, usize, u64)>;
static SEEN: Mutex<Option<(Instant, Seen)>> = Mutex::new(None);

fn read_u32(at: usize) -> Option<u32> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if at < 0x10000 {
        return None;
    }
    let mut v = 0u32;
    let mut got = 0usize;
    // SAFETY: reads this process's memory into a local; an unmapped address fails, not faults.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, (&raw mut v).cast(), 4, &mut got) };
    (ok != 0 && got == 4).then_some(v)
}

extern "win64" fn hit(rcx: usize, rdx: usize, ret: usize, id: usize) {
    let site = ret.wrapping_sub(BASE.load(Ordering::Relaxed));
    let state = if id < 3 { read_u32(rcx.wrapping_add(0x4ec)).map_or(u64::MAX, u64::from) } else { u64::MAX };
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let (since, map) = seen.get_or_insert_with(|| (Instant::now(), HashMap::new()));
    let e = map.entry((id as u8, site)).or_insert((0, 0, 0, 0));
    *e = (e.0 + 1, rcx, rdx, state);
    if since.elapsed().as_secs() >= 2 {
        let mut rows: Vec<_> = map.iter().collect();
        rows.sort_by_key(|(k, _)| **k);
        for ((id, s), (n, rcx, rdx, st)) in rows {
            let st = if *st == u64::MAX { "-".to_string() } else { format!("{st:#x}") };
            tracing::info!(
                "flashlight probe: fn +{:#x} from title+{s:#x} x{n} rcx {rcx:#x} rdx {rdx:#x} [rcx+0x4ec] {st}",
                TARGETS[*id as usize].0
            );
        }
        map.clear();
        *since = Instant::now();
    }
}

/// One shim per target: keeps the four argument registers and xmm0-3, logs (rcx, rdx, the
/// return address, the target's index) and goes on into the original.
macro_rules! shim {
    ($name:ident, $id:literal, $orig:ident) => {
        #[unsafe(naked)]
        extern "win64" fn $name() {
            core::arch::naked_asm!(
                "push rcx",
                "push rdx",
                "push r8",
                "push r9",
                "sub rsp, 0x68",
                "movdqu [rsp + 0x20], xmm0",
                "movdqu [rsp + 0x30], xmm1",
                "movdqu [rsp + 0x40], xmm2",
                "movdqu [rsp + 0x50], xmm3",
                "mov r8, [rsp + 0x88]",
                concat!("mov r9, ", $id),
                "call {hit}",
                "movdqu xmm0, [rsp + 0x20]",
                "movdqu xmm1, [rsp + 0x30]",
                "movdqu xmm2, [rsp + 0x40]",
                "movdqu xmm3, [rsp + 0x50]",
                "add rsp, 0x68",
                "pop r9",
                "pop r8",
                "pop rdx",
                "pop rcx",
                "jmp qword ptr [rip + {orig}]",
                hit = sym hit,
                orig = sym $orig,
            )
        }
    };
}
shim!(shim0, "0", ORIG0);
shim!(shim1, "1", ORIG1);
shim!(shim2, "2", ORIG2);
shim!(shim3, "3", ORIG3);

/// Places the probe's hooks when `VCRR_FLASHLIGHT_PROBE=1`. Call before the title runs.
pub fn install(base: usize, size: usize) {
    if !std::env::var("VCRR_FLASHLIGHT_PROBE").is_ok_and(|v| v.trim() == "1") {
        return;
    }
    BASE.store(base, Ordering::Relaxed);
    let shims: [(usize, &AtomicUsize); 4] = [
        (shim0 as *const () as usize, &ORIG0),
        (shim1 as *const () as usize, &ORIG1),
        (shim2 as *const () as usize, &ORIG2),
        (shim3 as *const () as usize, &ORIG3),
    ];
    for (&(at, prologue), (shim, orig)) in TARGETS.iter().zip(shims) {
        let line = if !crate::hair::matches(base, size, at, prologue) {
            format!("flashlight probe: +{at:#x} left out: not the code expected (another build?)")
        } else {
            // SAFETY: a function start of the build checked above whose first bytes are whole
            // instructions (pushes) no branch enters, before the title runs; the shim keeps the
            // argument registers and goes on into the original.
            match unsafe { detour(base + at, prologue, &[], shim, orig) } {
                Ok(()) => format!("flashlight probe: +{at:#x} hooked"),
                Err(e) => format!("flashlight probe: +{at:#x} not hooked: {e}"),
            }
        };
        println!("title patch    {line}");
        tracing::info!("{line}");
    }
}
