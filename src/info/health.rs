//! How the computer is doing: CPU, memory, disk, battery, temperature and
//! uptime, read straight from `/proc` and `/sys` on Linux and asked of the
//! system on Windows. Everything stays on this machine. Whatever can't be
//! read (most of it on macOS, for now) is `None`.

use std::fs;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Health {
    pub host: Option<String>,
    pub os: Option<String>,
    pub kernel: Option<String>,
    /// Seconds since boot.
    pub uptime: Option<u64>,
    /// Busy share of all cores, 0..1, since the last sample.
    pub cpu: Option<f32>,
    pub cores: usize,
    pub load: Option<f32>,
    /// Used and total, in bytes.
    pub memory: Option<(u64, u64)>,
    pub disk: Option<(u64, u64)>,
    pub battery: Option<Battery>,
    /// The hottest sensor, in °C.
    pub temperature: Option<f32>,
}

/// Something worth MIMO's reaction.
#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    PluggedIn,
    Unplugged,
    BatteryLow,
    /// The CPU has been pegged for a while.
    Busy,
}

/// Samples every couple of seconds and notices changes.
#[derive(Default)]
pub struct Sampler {
    pub health: Health,
    cpu_ticks: Option<(u64, u64)>,
    next: f32,
    busy_for: f32,
    warned_low: bool,
    warned_busy: bool,
}

const EVERY: f32 = 2.0;

impl Sampler {
    pub fn update(&mut self, dt: f32) -> Option<Change> {
        self.next -= dt;
        if self.next > 0.0 {
            return None;
        }
        self.next = EVERY;
        let before = self.health.battery;
        self.sample();
        self.judge(before)
    }

    /// What changed since the last sample (with the battery as it was).
    fn judge(&mut self, before: Option<Battery>) -> Option<Change> {
        let now = self.health.battery;

        // The CPU near its limit for half a minute.
        if self.health.cpu.is_some_and(|c| c > 0.9) {
            self.busy_for += EVERY;
        } else {
            self.busy_for = 0.0;
            self.warned_busy = false;
        }
        if self.busy_for >= 30.0 && !self.warned_busy {
            self.warned_busy = true;
            return Some(Change::Busy);
        }
        match (before, now) {
            (Some(b), Some(n)) if !b.charging && n.charging => {
                self.warned_low = false;
                return Some(Change::PluggedIn);
            }
            (Some(b), Some(n)) if b.charging && !n.charging => return Some(Change::Unplugged),
            _ => {}
        }
        if let Some(n) = now
            && !n.charging
            && n.percent <= 15
            && !self.warned_low
        {
            self.warned_low = true;
            return Some(Change::BatteryLow);
        }
        None
    }

    fn sample(&mut self) {
        let h = &mut self.health;
        h.cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        if let Some(ticks) = sample_system(h) {
            if let Some(before) = self.cpu_ticks {
                h.cpu = cpu_share(before, ticks);
            }
            self.cpu_ticks = Some(ticks);
        }
    }
}

/// Fills in what the system tells; returns the CPU's (idle, total) ticks.
#[cfg(not(windows))]
fn sample_system(h: &mut Health) -> Option<(u64, u64)> {
    let read = |path: &str| fs::read_to_string(path).ok();
    if h.host.is_none() {
        h.host = read("/proc/sys/kernel/hostname").map(|s| s.trim().to_string());
        h.kernel = read("/proc/sys/kernel/osrelease").map(|s| s.trim().to_string());
        h.os = read("/etc/os-release").and_then(|s| os_name(&s));
    }
    h.uptime = read("/proc/uptime").and_then(|s| uptime(&s));
    h.load = read("/proc/loadavg").and_then(|s| s.split_whitespace().next()?.parse().ok());
    h.memory = read("/proc/meminfo").and_then(|s| memory(&s));
    h.disk = disk("/");
    h.battery = battery();
    h.temperature = temperature();
    read("/proc/stat").and_then(|s| cpu_ticks(&s))
}

#[cfg(windows)]
fn sample_system(h: &mut Health) -> Option<(u64, u64)> {
    if h.host.is_none() {
        h.host = std::env::var("COMPUTERNAME").ok();
        h.os = Some("Windows".to_string());
    }
    h.uptime = Some(windows::uptime());
    h.memory = windows::memory();
    h.disk = windows::disk();
    h.battery = windows::battery();
    windows::cpu_ticks()
}

#[cfg(windows)]
mod windows {
    use super::Battery;
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows_sys::Win32::System::SystemInformation::{
        GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
    };
    use windows_sys::Win32::System::Threading::GetSystemTimes;

    pub fn uptime() -> u64 {
        // SAFETY: no arguments, no state.
        let millis = unsafe { GetTickCount64() };
        millis / 1000
    }

    pub fn memory() -> Option<(u64, u64)> {
        // SAFETY: a zeroed struct with its length set, for the call to fill.
        let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
            return None;
        }
        let total = status.ullTotalPhys;
        Some((total.saturating_sub(status.ullAvailPhys), total))
    }

    pub fn disk() -> Option<(u64, u64)> {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
        let path: Vec<u16> = format!("{drive}\\").encode_utf16().chain([0]).collect();
        let (mut free, mut total, mut all_free) = (0u64, 0u64, 0u64);
        // SAFETY: a nul-terminated wide string and three out-parameters.
        if unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut total, &mut all_free) } == 0
        {
            return None;
        }
        Some((total.saturating_sub(free), total))
    }

    pub fn battery() -> Option<Battery> {
        // SAFETY: a zeroed struct for the call to fill.
        let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
            return None;
        }
        // 128 means there is no battery, 255 that it's unknown.
        if status.BatteryFlag & 128 != 0 || status.BatteryLifePercent > 100 {
            return None;
        }
        Some(Battery {
            percent: status.BatteryLifePercent,
            charging: status.ACLineStatus == 1,
        })
    }

    pub fn cpu_ticks() -> Option<(u64, u64)> {
        let zero = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let (mut idle, mut kernel, mut user) = (zero, zero, zero);
        // SAFETY: three out-parameters.
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
            return None;
        }
        let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        // Kernel time already includes the idle time.
        Some((ticks(idle), ticks(kernel) + ticks(user)))
    }
}

#[cfg_attr(windows, allow(dead_code))]
fn os_name(text: &str) -> Option<String> {
    text.lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        .map(|v| {
            // "Fedora Linux 43 (Workstation Edition)" → "Fedora Linux 43".
            let name = v.trim_matches('"');
            name.split(" (").next().unwrap_or(name).to_string()
        })
}

#[cfg_attr(windows, allow(dead_code))]
fn uptime(text: &str) -> Option<u64> {
    let seconds: f64 = text.split_whitespace().next()?.parse().ok()?;
    Some(seconds as u64)
}

/// (idle, total) ticks of all CPUs.
#[cfg_attr(windows, allow(dead_code))]
fn cpu_ticks(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().find(|l| l.starts_with("cpu "))?;
    let values: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|v| v.parse().ok())
        .collect();
    if values.len() < 4 {
        return None;
    }
    // idle + iowait count as not busy.
    let idle = values[3] + values.get(4).copied().unwrap_or(0);
    Some((idle, values.iter().sum()))
}

fn cpu_share(before: (u64, u64), now: (u64, u64)) -> Option<f32> {
    let total = now.1.checked_sub(before.1)?;
    let idle = now.0.checked_sub(before.0)?;
    if total == 0 {
        return None;
    }
    Some(1.0 - idle as f32 / total as f32)
}

#[cfg_attr(windows, allow(dead_code))]
fn memory(text: &str) -> Option<(u64, u64)> {
    let field = |name: &str| -> Option<u64> {
        let line = text.lines().find(|l| l.starts_with(name))?;
        let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
        Some(kb * 1024)
    };
    let total = field("MemTotal:")?;
    let available = field("MemAvailable:")?;
    Some((total.saturating_sub(available), total))
}

#[cfg(unix)]
fn disk(path: &str) -> Option<(u64, u64)> {
    let c_path = std::ffi::CString::new(path).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: a valid C string and a zeroed struct for the call to fill.
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) } != 0 {
        return None;
    }
    let block = stat.f_frsize as u64;
    let total = stat.f_blocks as u64 * block;
    let free = stat.f_bavail as u64 * block;
    Some((total.saturating_sub(free), total))
}

#[cfg_attr(windows, allow(dead_code))]
fn battery() -> Option<Battery> {
    let dir = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in dir.flatten() {
        let path = entry.path();
        let kind = fs::read_to_string(path.join("type")).unwrap_or_default();
        if kind.trim() != "Battery" {
            continue;
        }
        let percent: u8 = fs::read_to_string(path.join("capacity"))
            .ok()?
            .trim()
            .parse()
            .ok()?;
        let status = fs::read_to_string(path.join("status")).unwrap_or_default();
        return Some(parse_battery(percent, &status));
    }
    None
}

#[cfg_attr(windows, allow(dead_code))]
fn parse_battery(percent: u8, status: &str) -> Battery {
    let status = status.trim();
    Battery {
        percent: percent.min(100),
        charging: status == "Charging" || status == "Full" || status == "Not charging",
    }
}

#[cfg_attr(windows, allow(dead_code))]
fn temperature() -> Option<f32> {
    let dir = fs::read_dir("/sys/class/thermal").ok()?;
    dir.flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("thermal_zone"))
        .filter_map(|e| fs::read_to_string(e.path().join("temp")).ok())
        .filter_map(|t| t.trim().parse::<f32>().ok())
        .map(|milli| milli / 1000.0)
        .filter(|c| (1.0..130.0).contains(c))
        .reduce(f32::max)
}

/// `9.1 GB`, `512 MB`.
pub fn bytes(n: u64) -> String {
    let gb = n as f64 / 1e9;
    if gb >= 1.0 {
        format!("{gb:.1} GB")
    } else {
        format!("{} MB", n / 1_000_000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_proc_files() {
        let stat = "cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 1 2 3 4\n";
        assert_eq!(cpu_ticks(stat), Some((850, 1000)));
        let later = (850 + 100, 1000 + 400);
        let share = cpu_share((850, 1000), later).unwrap();
        assert!((share - 0.75).abs() < 1e-6);
        assert_eq!(cpu_share((10, 10), (10, 10)), None);

        let meminfo = "MemTotal:       16000000 kB\nMemFree:  1 kB\nMemAvailable:    6000000 kB\n";
        assert_eq!(
            memory(meminfo),
            Some((10_000_000 * 1024, 16_000_000 * 1024))
        );
        assert_eq!(uptime("12345.67 999.0\n"), Some(12345));
        assert_eq!(
            os_name("NAME=Fedora\nPRETTY_NAME=\"Fedora Linux 43 (Workstation Edition)\"\n")
                .as_deref(),
            Some("Fedora Linux 43")
        );
        assert_eq!(
            parse_battery(150, "Discharging\n"),
            Battery {
                percent: 100,
                charging: false
            }
        );
        assert!(parse_battery(80, "Charging").charging);
        assert_eq!(bytes(9_100_000_000), "9.1 GB");
        assert_eq!(bytes(512_000_000), "512 MB");
    }

    #[test]
    fn notices_the_charger_a_low_battery_and_a_busy_cpu_once() {
        let mut s = Sampler::default();
        let battery = |percent, charging| Some(Battery { percent, charging });
        s.health.battery = battery(50, true);
        assert_eq!(s.judge(battery(50, false)), Some(Change::PluggedIn));
        s.health.battery = battery(50, false);
        assert_eq!(s.judge(battery(50, true)), Some(Change::Unplugged));
        s.health.battery = battery(12, false);
        assert_eq!(s.judge(battery(16, false)), Some(Change::BatteryLow));
        assert_eq!(s.judge(battery(12, false)), None, "only once");

        s.health.battery = None;
        s.health.cpu = Some(0.97);
        let mut said = 0;
        for _ in 0..40 {
            said += (s.judge(None) == Some(Change::Busy)) as u32;
        }
        assert_eq!(said, 1);
    }

    #[test]
    fn sampling_this_machine_does_not_panic() {
        let mut s = Sampler::default();
        s.update(10.0);
        s.update(10.0);
        assert!(s.health.cores >= 1);
    }
}
