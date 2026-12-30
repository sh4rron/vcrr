//! What this PC has: the graphics card and its memory and driver, the RAM and page file, the
//! power source, and the drive the game is on.

use std::path::Path;

use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Hardware {
    pub gpu: String,
    pub vram_gb: f64,
    pub nvidia: bool,
    /// Non-RTX NVIDIA card (GTX 16-series, 10-series, etc.): uses AMD FSR 3.1 instead of DLSS.
    pub gtx: bool,
    /// An RTX 40 or later: DLSS frame generation.
    pub framegen: bool,
    /// Modern GPU suitable for VCRR Native engine by default (RTX 20+ or non-NVIDIA 6 GB+ VRAM).
    pub native_ready: bool,
    /// NVIDIA's own number (e.g. "596.21"), else Windows' driver version.
    pub driver: String,
    /// NVIDIA's number as a value, for the "old driver" check.
    pub driver_major: Option<u32>,
    pub ram_gb: f64,
    pub pagefile_gb: f64,
    /// Windows manages the page file's size (it grows when needed).
    pub pagefile_managed: bool,
    pub cores: usize,
    /// A battery is fitted: a laptop.
    pub laptop: bool,
    /// The main display's mode, in pixels.
    pub display: Option<(u32, u32)>,
}

impl Hardware {
    /// Non-RTX NVIDIA card (GTX 1650/1660/10-series): no Tensor/RT cores, so FSR 3.1 + Classic engine fit best.
    pub fn is_gtx(&self) -> bool {
        self.gtx || (self.nvidia && rtx_generation(&self.gpu).is_none() && !self.gpu.is_empty())
    }
}

/// `PagingFiles` (Session Manager\Memory Management): "?:\pagefile.sys" or a size of "0 0" means
/// Windows sizes it.
pub fn pagefile_managed(paging_files: &str) -> bool {
    paging_files.split(['\0', '\n']).map(str::trim).filter(|l| !l.is_empty()).any(|l| {
        l.starts_with("?:") || l.ends_with(" 0 0")
    })
}

#[cfg(windows)]
fn paging_files() -> Option<String> {
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_MULTI_SZ, RegGetValueW};
    use windows::core::w;
    let mut buf = vec![0u16; 2048];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: the buffer and its size in bytes are passed together.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management"),
            w!("PagingFiles"),
            RRF_RT_REG_MULTI_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    status.is_ok().then(|| String::from_utf16_lossy(&buf[..(size as usize / 2).min(buf.len())]))
}

/// The RTX generation from a card's name: 4 for "RTX 4060 Laptop GPU", 5 for "RTX 5070".
pub fn rtx_generation(name: &str) -> Option<u32> {
    let rest = &name[name.find("RTX")? + 3..];
    let digits: String = rest.trim_start().chars().take_while(char::is_ascii_digit).collect();
    // Anything but four digits (an "RTX A4000") counts as none.
    (digits.len() == 4).then(|| digits[..1].parse().ok()).flatten()
}

/// NVIDIA's driver number from the Windows driver version `a.b.c.d`: the last five digits of
/// `c` and `d` together, e.g. 32.0.15.9621 -> 596.21.
pub fn nvidia_driver(umd: u64) -> (String, u32) {
    let c = (umd >> 16) & 0xffff;
    let d = umd & 0xffff;
    let n = (c % 10) * 10000 + d;
    (format!("{}.{:02}", n / 100, n % 100), (n / 100) as u32)
}

#[cfg(windows)]
pub fn detect() -> Hardware {
    use windows::Win32::Graphics::Dxgi::*;
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::core::Interface;

    let mut hw = Hardware { cores: std::thread::available_parallelism().map_or(0, |n| n.get()), ..Default::default() };
    // SAFETY: plain DXGI enumeration; every call's result is checked.
    unsafe {
        if let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() {
            let mut best: Option<(usize, IDXGIAdapter1, DXGI_ADAPTER_DESC1)> = None;
            for i in 0.. {
                let Ok(adapter) = factory.EnumAdapters1(i) else { break };
                let Ok(desc) = adapter.GetDesc1() else { continue };
                if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                    continue;
                }
                if best.as_ref().is_none_or(|b| desc.DedicatedVideoMemory > b.0) {
                    best = Some((desc.DedicatedVideoMemory, adapter, desc));
                }
            }
            if let Some((vram, adapter, desc)) = best {
                let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
                hw.gpu = String::from_utf16_lossy(&desc.Description[..len]).trim().to_string();
                hw.vram_gb = vram as f64 / (1u64 << 30) as f64;
                hw.nvidia = desc.VendorId == 0x10de;
                hw.gtx = hw.nvidia && rtx_generation(&hw.gpu).is_none() && !hw.gpu.is_empty();
                hw.framegen = hw.nvidia && rtx_generation(&hw.gpu).is_some_and(|g| g >= 4);
                hw.native_ready = (hw.nvidia && rtx_generation(&hw.gpu).is_some_and(|g| g >= 2) && hw.vram_gb >= 5.5)
                    || (!hw.nvidia && hw.vram_gb >= 6.0);
                if let Ok(umd) = adapter.CheckInterfaceSupport(&IDXGIDevice::IID) {
                    let umd = umd as u64;
                    if hw.nvidia {
                        let (text, major) = nvidia_driver(umd);
                        hw.driver = text;
                        hw.driver_major = Some(major);
                    } else {
                        hw.driver = format!("{}.{}.{}.{}", umd >> 48, (umd >> 32) & 0xffff, (umd >> 16) & 0xffff, umd & 0xffff);
                    }
                }
            }
        }
        let mut mem = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        if GlobalMemoryStatusEx(&mut mem).is_ok() {
            let gb = |b: u64| b as f64 / (1u64 << 30) as f64;
            hw.ram_gb = gb(mem.ullTotalPhys);
            hw.pagefile_gb = gb(mem.ullTotalPageFile.saturating_sub(mem.ullTotalPhys));
        }
    }
    hw.pagefile_managed = paging_files().is_some_and(|p| pagefile_managed(&p));
    hw.laptop = power().battery;
    hw.display = display();
    hw
}

/// The main display's current mode (pixels, whatever Windows' scaling).
#[cfg(windows)]
pub fn display() -> Option<(u32, u32)> {
    use windows::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};
    let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    // SAFETY: a plain query into a sized DEVMODEW.
    unsafe { EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut mode) }
        .as_bool()
        .then_some((mode.dmPelsWidth, mode.dmPelsHeight))
        .filter(|&(w, h)| w > 0 && h > 0)
}

#[cfg(not(windows))]
pub fn display() -> Option<(u32, u32)> {
    None
}

#[cfg(not(windows))]
pub fn detect() -> Hardware {
    Hardware::default()
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Drive {
    /// The drive's disk spins (a hard disk): Windows says it "incurs a seek penalty".
    pub hdd: Option<bool>,
    pub free_gb: Option<f64>,
}

#[cfg(windows)]
pub fn drive(path: &Path) -> Drive {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::*;
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::*;
    use windows::core::HSTRING;

    let mut out = Drive::default();
    let text = path.to_string_lossy();
    let mut free = 0u64;
    // SAFETY: the strings live through the calls; the handle is closed.
    unsafe {
        if GetDiskFreeSpaceExW(&HSTRING::from(text.as_ref()), Some(&mut free), None, None).is_ok() {
            out.free_gb = Some(free as f64 / (1u64 << 30) as f64);
        }
        let letter = text.chars().next().filter(|c| c.is_ascii_alphabetic() && text[1..].starts_with(':'));
        let Some(letter) = letter else { return out };
        let volume = HSTRING::from(format!(r"\\.\{letter}:"));
        let Ok(handle) = CreateFileW(
            &volume,
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        ) else {
            return out;
        };
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceSeekPenaltyProperty,
            QueryType: PropertyStandardQuery,
            ..Default::default()
        };
        let mut answer = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
        let mut returned = 0u32;
        if DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&query as *const _ as *const _),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some(&mut answer as *mut _ as *mut _),
            size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            Some(&mut returned),
            None,
        )
        .is_ok()
        {
            out.hdd = Some(answer.IncursSeekPenalty);
        }
        let _ = CloseHandle(handle);
    }
    out
}

#[cfg(not(windows))]
pub fn drive(_path: &Path) -> Drive {
    Drive::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rtx_generations() {
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 4060 Laptop GPU"), Some(4));
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 5070 Ti"), Some(5));
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 3060"), Some(3));
        assert_eq!(rtx_generation("NVIDIA RTX A4000"), None);
        assert_eq!(rtx_generation("AMD Radeon RX 7800 XT"), None);
    }

    #[test]
    fn managed_page_files() {
        assert!(pagefile_managed("?:\\pagefile.sys\0\0"));
        assert!(pagefile_managed("C:\\pagefile.sys 0 0\0"));
        assert!(!pagefile_managed("C:\\pagefile.sys 8192 8192\0"));
        assert!(!pagefile_managed(""));
    }

    #[test]
    fn nvidia_driver_numbers() {
        // 32.0.15.9621
        let umd = (32u64 << 48) | (15 << 16) | 9621;
        assert_eq!(nvidia_driver(umd), ("596.21".to_string(), 596));
        // 31.0.15.6603 -> 566.03
        let umd = (31u64 << 48) | (15 << 16) | 6603;
        assert_eq!(nvidia_driver(umd).0, "566.03");
    }
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Power {
    /// A battery is fitted (a laptop).
    pub battery: bool,
    /// Running from the battery now, not the charger.
    pub on_battery: bool,
    /// "saver", "balanced", "high", "ultimate" or "other".
    pub plan: String,
    /// Windows holds the processor back though the PC is on mains (its energy saver).
    pub held_back: bool,
}

/// Windows' built-in power plans, by their fixed GUIDs.
pub fn plan_name(guid: &str) -> &'static str {
    match guid.to_ascii_lowercase().trim_matches(['{', '}']) {
        "a1841308-3541-4fab-bc81-f71556f20b4a" => "saver",
        "381b4222-f694-41f0-9685-ff5bb260df2e" => "balanced",
        "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c" => "high",
        "e9a42b02-d5df-448d-aa00-03f14749eb61" => "ultimate",
        _ => "other",
    }
}

#[cfg(windows)]
pub fn power() -> Power {
    use windows::Win32::System::Power::{GetSystemPowerStatus, PowerGetActiveScheme, SYSTEM_POWER_STATUS};
    let mut out = Power::default();
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: out-parameters to locals; the scheme GUID PowerGetActiveScheme allocates is freed.
    unsafe {
        if GetSystemPowerStatus(&mut status).is_ok() {
            // BatteryFlag 128: no battery; 255: unknown.
            out.battery = status.BatteryFlag != 128 && status.BatteryFlag != 255;
            out.on_battery = out.battery && status.ACLineStatus == 0;
        }
        let mut guid: *mut windows::core::GUID = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut guid).is_ok() && !guid.is_null() {
            out.plan = plan_name(&format!("{:?}", *guid)).to_string();
            let _ = windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(guid.cast())));
        }
    }
    out.held_back = vcrr_core::power_mode::held_back_now();
    out
}

#[cfg(not(windows))]
pub fn power() -> Power {
    Power::default()
}

/// The card the last run drew on, from its log: `host device: selected ... adapter adapter=NAME
/// vendor=...`, else the header's `gpu            NAME (vendor 0x10de, ...` line.
pub fn adapter_in_log(log: &str) -> Option<String> {
    let log = crate::errors::plain(log);
    for line in log.lines().take(20_000) {
        if line.contains("host device: selected")
            && let Some(at) = line.find(" adapter=")
        {
            let rest = &line[at + 9..];
            let end = rest.find(" vendor=").unwrap_or(rest.len());
            return Some(rest[..end].trim_matches('"').trim().to_string());
        }
        if let Some((_, rest)) = line.split_once("PC renderer: the card: ")
            && let Some((name, _)) = rest.split_once(", LUID")
        {
            return Some(name.trim().to_string());
        }
        if let Some(rest) = line.strip_prefix("gpu ")
            && let Some(end) = rest.find(" (vendor")
        {
            return Some(rest[..end].trim().to_string());
        }
    }
    None
}

#[cfg(test)]
mod power_tests {
    use super::*;

    #[test]
    fn plans_by_guid() {
        assert_eq!(plan_name("{A1841308-3541-4FAB-BC81-F71556F20B4A}"), "saver");
        assert_eq!(plan_name("381b4222-f694-41f0-9685-ff5bb260df2e"), "balanced");
        assert_eq!(plan_name("00000000-0000-0000-0000-000000000000"), "other");
    }

    #[test]
    fn adapter_from_a_log() {
        let log = "x\n2026-12-13T05:32:39.833188Z  INFO vcrr_gpu::host: host device: selected high-performance adapter adapter=NVIDIA GeForce RTX 4060 Laptop GPU vendor=0x10de vram_mb=7956\n";
        assert_eq!(adapter_in_log(log).as_deref(), Some("NVIDIA GeForce RTX 4060 Laptop GPU"));
        let head = "gpu            AMD Radeon 780M Graphics (vendor 0x1002, device 0x15bf), driver 32.0.12011.1036";
        assert_eq!(adapter_in_log(head).as_deref(), Some("AMD Radeon 780M Graphics"));
        let native = "\u{1b}[2m2026-12-29T16:27:48Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m vcrr_pc::render::card: PC renderer: the card: NVIDIA GeForce RTX 4060 Laptop GPU, LUID 000000000001550f, 7956 MiB";
        assert_eq!(adapter_in_log(native).as_deref(), Some("NVIDIA GeForce RTX 4060 Laptop GPU"));
        assert_eq!(adapter_in_log("nothing"), None);
    }
}
