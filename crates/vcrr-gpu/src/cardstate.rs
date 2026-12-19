//! What the card itself did over each minute, by NVIDIA's own count (NVML,
//! `nvml.dll` from the driver): its graphics clock, temperature and power,
//! and for how many seconds the driver held its clocks down, and why.
//!
//! Reports of a run whose frame rate falls by a third or more at once and
//! stays there, with the same draws, the same memory and the card busy all
//! the time, cannot be told apart in `play.log` from what the layer counts:
//! a card that slowed down (heat, a power limit) and a scene that costs more
//! give the same frame line. This line tells them apart. It is written once
//! a minute, beside the session watch's line (`crate::sessionwatch`), on a
//! thread of its own that reads
//! the card once a second: NVML's reads can take milliseconds, and the
//! frame's threads never wait for them.
//!
//! Only for an NVIDIA host card: elsewhere, or without `nvml.dll`, nothing
//! is loaded and nothing is written.

use std::ffi::{c_char, c_void};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Duration;

/// The host card's PCI ids, `device << 16 | vendor` as NVML gives them
/// (0 before the host device is made).
static ADAPTER: AtomicU32 = AtomicU32::new(0);

const NVIDIA: u32 = 0x10DE;

/// Seconds a line covers.
const EVERY: u32 = 60;

/// The host device's adapter: its PCI vendor and device ids.
pub(crate) fn adapter(vendor: u32, device: u32) {
    ADAPTER.store(pci_ids(vendor, device), Relaxed);
}

/// PCI vendor and device ids as NVML's `pciDeviceId` combines them.
const fn pci_ids(vendor: u32, device: u32) -> u32 {
    (device & 0xFFFF) << 16 | vendor & 0xFFFF
}

/// Once a second from the frame line: starts the reading thread the first
/// time, for an NVIDIA host card while the session watch is on.
pub(crate) fn second() {
    static STARTED: OnceLock<()> = OnceLock::new();
    let mut ids = ADAPTER.load(Relaxed);
    if ids == 0
        && let Some((vendor, device)) = crate::host::adapter_ids()
    {
        adapter(vendor, device);
        ids = ADAPTER.load(Relaxed);
    }
    if ids & 0xFFFF != NVIDIA {
        return;
    }
    STARTED.get_or_init(|| {
        let spawned = std::thread::Builder::new().name("vcrr card state".into()).spawn(move || {
            let Some(nvml) = Nvml::load(ids) else { return };
            let mut minute = Minute::default();
            loop {
                std::thread::sleep(Duration::from_secs(1));
                if let Some(line) = minute.add(nvml.read()) {
                    tracing::info!("{line}");
                }
            }
        });
        if let Err(e) = spawned {
            tracing::debug!("card state: no thread: {e}");
        }
    });
}

/// One second's reading; a field NVML did not give is `None`.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Reading {
    pub(crate) clock_mhz: Option<u32>,
    pub(crate) temp_c: Option<u32>,
    pub(crate) power_mw: Option<u32>,
    pub(crate) limit_mw: Option<u32>,
    /// NVML's clock event reasons ([`REASONS`]).
    pub(crate) reasons: Option<u64>,
}

/// NVML's clock event reasons (`nvmlClocksEventReason*`), as the line names
/// them. Idle is left out: an idle card is not a slow one.
const REASONS: [(u64, &str); 8] = [
    (0x4, "the power limit"),
    (0x8, "a hardware slowdown"),
    (0x20, "the driver's temperature limit"),
    (0x40, "the hardware's temperature limit"),
    (0x80, "the power supply's brake"),
    (0x2, "applications' clock settings"),
    (0x10, "sync boost"),
    (0x100, "the display's clock setting"),
];

/// A minute's readings, gathered (module comment).
#[derive(Default)]
pub(crate) struct Minute {
    secs: u32,
    clock: Span,
    temp: Span,
    power: Span,
    limit_mw: Option<u32>,
    /// Seconds with each of [`REASONS`].
    held: [u32; REASONS.len()],
}

/// The mean, least and most of a figure's readings.
#[derive(Default, Clone, Copy)]
struct Span {
    n: u32,
    sum: u64,
    least: u32,
    most: u32,
}

impl Span {
    fn add(&mut self, v: Option<u32>) {
        let Some(v) = v else { return };
        if self.n == 0 {
            (self.least, self.most) = (v, v);
        }
        self.n += 1;
        self.sum += u64::from(v);
        self.least = self.least.min(v);
        self.most = self.most.max(v);
    }

    fn mean(&self) -> Option<u64> {
        (self.n != 0).then(|| self.sum / u64::from(self.n))
    }
}

impl Minute {
    /// Adds a second's reading; after [`EVERY`] of them, the line and a new
    /// minute.
    pub(crate) fn add(&mut self, r: Reading) -> Option<String> {
        self.secs += 1;
        self.clock.add(r.clock_mhz);
        self.temp.add(r.temp_c);
        self.power.add(r.power_mw);
        self.limit_mw = r.limit_mw.or(self.limit_mw);
        if let Some(reasons) = r.reasons {
            for (held, (bit, _)) in self.held.iter_mut().zip(REASONS) {
                *held += u32::from(reasons & bit != 0);
            }
        }
        if self.secs < EVERY {
            return None;
        }
        let line = self.line();
        *self = Minute::default();
        line
    }

    /// The minute's words; none when NVML gave nothing at all.
    fn line(&self) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(mean) = self.clock.mean() {
            parts.push(format!(
                "graphics clock {mean} MHz on average, from {} to {}",
                self.clock.least, self.clock.most
            ));
        }
        if self.temp.n != 0 {
            parts.push(format!("temperature {} to {} C", self.temp.least, self.temp.most));
        }
        if let Some(mean) = self.power.mean() {
            let limit = self.limit_mw.map_or(String::new(), |l| format!(" of a limit of {} W", l / 1000));
            parts.push(format!("power {} W on average{limit}", mean / 1000));
        }
        if parts.is_empty() {
            return None;
        }
        let held: Vec<String> = self
            .held
            .iter()
            .zip(REASONS)
            .filter(|(s, _)| **s != 0)
            .map(|(s, (_, name))| format!("{name} {s} s"))
            .collect();
        let held = if held.is_empty() { "none".to_owned() } else { held.join(", ") };
        Some(format!(
            "  the card over the last minute (NVIDIA's count): {}; clocks held down by: {held}",
            parts.join("; ")
        ))
    }
}

/// NVML's calls for the host card.
struct Nvml {
    device: *mut c_void,
    clock: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32,
    temperature: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32,
    power: unsafe extern "C" fn(*mut c_void, *mut u32) -> i32,
    limit: unsafe extern "C" fn(*mut c_void, *mut u32) -> i32,
    reasons: Option<unsafe extern "C" fn(*mut c_void, *mut u64) -> i32>,
}

/// `nvmlPciInfo_t` (`nvmlDeviceGetPciInfo_v3`).
#[repr(C)]
struct PciInfo {
    bus_id_legacy: [c_char; 16],
    domain: u32,
    bus: u32,
    device: u32,
    /// `device << 16 | vendor`.
    pci_device_id: u32,
    pci_sub_system_id: u32,
    bus_id: [c_char; 32],
}

const _: () = assert!(size_of::<PciInfo>() == 68);

/// `NVML_CLOCK_GRAPHICS`, `NVML_TEMPERATURE_GPU`.
const CLOCK_GRAPHICS: u32 = 0;
const TEMPERATURE_GPU: u32 = 0;

impl Nvml {
    /// NVML, and the card of `ids` among its devices (the only one when
    /// none matches and there is one); `None`, said once, without them.
    fn load(ids: u32) -> Option<Self> {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
        let name: Vec<u16> = "nvml.dll\0".encode_utf16().collect();
        // SAFETY: a terminated name; only the system's folder is searched.
        let module = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        if module.is_null() {
            tracing::info!("card state: no nvml.dll in the system's folder: the card's clocks are not logged");
            return None;
        }
        macro_rules! f {
            ($name:literal, $ty:ty) => {
                // SAFETY: NVML's export of that name, with its signature from
                // NVML's header.
                unsafe { GetProcAddress(module, concat!($name, "\0").as_ptr()) }
                    .map(|f| unsafe { std::mem::transmute::<_, $ty>(f) })
            };
        }
        type Status = unsafe extern "C" fn() -> i32;
        type Count = unsafe extern "C" fn(*mut u32) -> i32;
        type Handle = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
        type Pci = unsafe extern "C" fn(*mut c_void, *mut PciInfo) -> i32;
        type ByKind = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
        type One = unsafe extern "C" fn(*mut c_void, *mut u32) -> i32;
        type Reasons = unsafe extern "C" fn(*mut c_void, *mut u64) -> i32;
        let (Some(init), Some(count), Some(handle), Some(pci), Some(clock), Some(temperature), Some(power), Some(limit)) = (
            f!("nvmlInit_v2", Status),
            f!("nvmlDeviceGetCount_v2", Count),
            f!("nvmlDeviceGetHandleByIndex_v2", Handle),
            f!("nvmlDeviceGetPciInfo_v3", Pci),
            f!("nvmlDeviceGetClockInfo", ByKind),
            f!("nvmlDeviceGetTemperature", ByKind),
            f!("nvmlDeviceGetPowerUsage", One),
            f!("nvmlDeviceGetEnforcedPowerLimit", One),
        ) else {
            tracing::info!("card state: nvml.dll lacks a call it needs: the card's clocks are not logged");
            return None;
        };
        let reasons =
            f!("nvmlDeviceGetCurrentClocksEventReasons", Reasons).or(f!("nvmlDeviceGetCurrentClocksThrottleReasons", Reasons));
        // SAFETY: NVML's calls as its header gives them, with places to fill.
        let device = unsafe {
            if init() != 0 {
                tracing::info!("card state: NVML did not start: the card's clocks are not logged");
                return None;
            }
            let mut n = 0;
            if count(&mut n) != 0 {
                n = 0;
            }
            let mut found = None;
            let mut only = None;
            for i in 0..n {
                let mut dev = std::ptr::null_mut();
                if handle(i, &mut dev) != 0 {
                    continue;
                }
                only = Some(dev);
                let mut info: PciInfo = std::mem::zeroed();
                if pci(dev, &mut info) == 0 && info.pci_device_id == ids {
                    found = Some(dev);
                    break;
                }
            }
            found.or(if n == 1 { only } else { None })
        };
        let Some(device) = device else {
            tracing::info!("card state: NVML does not name the host card: its clocks are not logged");
            return None;
        };
        tracing::info!("card state: the card's clocks, temperature and power are logged once a minute (NVML)");
        Some(Nvml { device, clock, temperature, power, limit, reasons })
    }

    fn read(&self) -> Reading {
        let one = |f: unsafe extern "C" fn(*mut c_void, *mut u32) -> i32| {
            let mut v = 0;
            // SAFETY: NVML's device and a place to fill.
            (unsafe { f(self.device, &mut v) } == 0).then_some(v)
        };
        let by_kind = |f: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32, kind| {
            let mut v = 0;
            // SAFETY: as above.
            (unsafe { f(self.device, kind, &mut v) } == 0).then_some(v)
        };
        let reasons = self.reasons.and_then(|f| {
            let mut v = 0;
            // SAFETY: as above.
            (unsafe { f(self.device, &mut v) } == 0).then_some(v)
        });
        Reading {
            clock_mhz: by_kind(self.clock, CLOCK_GRAPHICS),
            temp_c: by_kind(self.temperature, TEMPERATURE_GPU),
            power_mw: one(self.power),
            limit_mw: one(self.limit),
            reasons,
        }
    }
}

// SAFETY: NVML's device handles may be used from any thread; the reading
// thread is the only user.
unsafe impl Send for Nvml {}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(clock: u32, temp: u32, power_w: u32, reasons: u64) -> Reading {
        Reading {
            clock_mhz: Some(clock),
            temp_c: Some(temp),
            power_mw: Some(power_w * 1000),
            limit_mw: Some(145_000),
            reasons: Some(reasons),
        }
    }

    #[test]
    fn a_minute_says_the_clock_temperature_power_and_why_the_clock_was_held() {
        let mut m = Minute::default();
        for _ in 0..EVERY - 20 {
            assert_eq!(m.add(reading(2700, 64, 120, 0)), None);
        }
        for i in 0..20 {
            let line = m.add(reading(1800, 87, 145, 0x4 | 0x40 | 0x1));
            assert_eq!(line.is_some(), i == 19);
            if let Some(l) = line {
                assert_eq!(
                    l,
                    "  the card over the last minute (NVIDIA's count): graphics clock 2400 MHz on average, from 1800 to \
                     2700; temperature 64 to 87 C; power 128 W on average of a limit of 145 W; clocks held down by: the \
                     power limit 20 s, the hardware's temperature limit 20 s"
                );
            }
        }
        // A new minute starts empty.
        assert_eq!(m.secs, 0);
        assert_eq!(m.held, [0; REASONS.len()]);
    }

    #[test]
    fn a_minute_with_nothing_held_and_nothing_read_is_said_so_or_not_at_all() {
        let mut m = Minute::default();
        let line = (0..EVERY).filter_map(|_| m.add(reading(2500, 60, 100, 0x1))).last();
        assert!(line.is_some_and(|l| l.ends_with("clocks held down by: none")));
        let mut m = Minute::default();
        assert_eq!((0..EVERY).filter_map(|_| m.add(Reading::default())).count(), 0);
    }

    #[test]
    fn the_adapter_ids_are_combined_as_nvml_gives_them() {
        // An RTX 5060: vendor 0x10de, device 0x2d05.
        assert_eq!(pci_ids(0x10DE, 0x2D05), 0x2D05_10DE);
    }
}
