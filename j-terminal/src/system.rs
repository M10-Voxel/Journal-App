//! The computer's load for the info bar: the processor, the memory and the battery, read from Windows only while the
//! bar is open (no service, no admin rights).
use crate::texts::Language;

/// One look at the computer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// The processor's load since the look before (0–1); none at the first look.
    pub cpu: Option<f32>,
    /// Memory in use and in all, in bytes.
    pub ram_used: u64,
    pub ram_total: u64,
    /// The battery's charge (0–100) and whether it is charging; none on a computer without one.
    pub battery: Option<(u8, bool)>,
}

/// Keeps the processor's times of the look before, for the load in between.
#[derive(Default)]
pub struct Sampler { last: Option<(u64, u64)> }

impl Sampler {
    pub fn sample(&mut self) -> Stats {
        let mut stats = read();
        if let Some((idle, total)) = cpu_times() {
            if let Some((last_idle, last_total)) = self.last {
                stats.cpu = load(idle - last_idle.min(idle), total - last_total.min(total));
            }
            self.last = Some((idle, total));
        }
        stats
    }
}

/// The share of the time not idle.
pub fn load(idle: u64, total: u64) -> Option<f32> {
    (total > 0).then(|| (1.0 - idle as f32 / total as f32).clamp(0.0, 1.0))
}

/// "7,9/15,6 GB" (with a point in English).
pub fn memory_text(used: u64, total: u64, language: Language) -> String {
    let gb = |bytes: u64| { let text = format!("{:.1}", bytes as f64 / (1u64 << 30) as f64); if language == Language::De { text.replace('.', ",") } else { text } };
    format!("{}/{} GB", gb(used), gb(total))
}

#[cfg(windows)]
fn cpu_times() -> Option<(u64, u64)> {
    use windows_sys::Win32::{Foundation::FILETIME, System::Threading::GetSystemTimes};
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 { return None; }
    let value = |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    // The kernel's time includes the idle time.
    Some((value(idle), value(kernel) + value(user)))
}

#[cfg(not(windows))]
fn cpu_times() -> Option<(u64, u64)> { None }

#[cfg(windows)]
fn read() -> Stats {
    use windows_sys::Win32::System::{Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS}, SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX}};
    let mut stats = Stats::default();
    let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut memory) } != 0 {
        stats.ram_total = memory.ullTotalPhys;
        stats.ram_used = memory.ullTotalPhys.saturating_sub(memory.ullAvailPhys);
    }
    let mut power = SYSTEM_POWER_STATUS::default();
    // 128: no battery; 255: unknown.
    if unsafe { GetSystemPowerStatus(&mut power) } != 0 && power.BatteryFlag & 128 == 0 && power.BatteryFlag != 255 && power.BatteryLifePercent <= 100 {
        stats.battery = Some((power.BatteryLifePercent, power.ACLineStatus == 1));
    }
    stats
}

#[cfg(not(windows))]
fn read() -> Stats { Stats::default() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_load_is_the_time_not_idle_and_memory_reads_in_gigabytes() {
        assert_eq!(load(75, 100), Some(0.25));
        assert_eq!(load(0, 0), None);
        assert_eq!(memory_text(8 << 30, 16 << 30, Language::De), "8,0/16,0 GB");
        assert_eq!(memory_text(3 << 29, 16 << 30, Language::En), "1.5/16.0 GB");
        let mut sampler = Sampler::default();
        assert!(sampler.sample().cpu.is_none(), "The first look has nothing to compare with.");
        let stats = sampler.sample();
        assert!(stats.ram_total == 0 || stats.ram_used <= stats.ram_total);
    }
}
