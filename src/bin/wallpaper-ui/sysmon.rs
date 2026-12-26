//! Measures the computer and this app once a second, on its own thread.

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW,
    PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    GetProcessTimes, GetSystemTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_VM_READ,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
use windows::core::w;

use wallpaper_rs::ipc;

const MB: f32 = 1024.0 * 1024.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Tray,
    Player,
    Converter,
    Window,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Usage {
    /// Percent of the whole computer.
    pub cpu: f32,
    pub ram_mb: f32,
    /// Percent of the busiest GPU engine, as in Task Manager.
    pub gpu: f32,
}

#[derive(Clone, Default, Debug)]
pub struct Sample {
    pub cpu: f32,
    pub ram_gb: f32,
    pub ram_total_gb: f32,
    pub gpu: f32,
    pub parts: Vec<(Part, Usage)>,
    pub fps: Option<f32>,
}

impl Sample {
    /// Everything that stays when this window is closed.
    pub fn wallpaper(&self) -> Usage {
        let mut t = Usage::default();
        for (p, u) in &self.parts {
            if *p != Part::Window {
                t.cpu += u.cpu;
                t.ram_mb += u.ram_mb;
                t.gpu += u.gpu;
            }
        }
        t
    }
}

fn ticks(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

fn system_times() -> (u64, u64) {
    let (mut idle, mut kernel, mut user) = Default::default();
    let _ = unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) };
    // Kernel time includes idle time.
    (ticks(idle), ticks(kernel) + ticks(user))
}

fn our_processes() -> Vec<(u32, bool)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut e = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            let len = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            match String::from_utf16_lossy(&e.szExeFile[..len]).as_str() {
                "wallpaper-rs.exe" => out.push((e.th32ProcessID, false)),
                "wallpaper-ui.exe" => out.push((e.th32ProcessID, true)),
                _ => {}
            }
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// CPU time used so far and private memory in use.
fn process(pid: u32) -> Option<(u64, f32)> {
    unsafe {
        let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ;
        let h = OpenProcess(access, false, pid).ok()?;
        let (mut a, mut b, mut kernel, mut user) = Default::default();
        let times = GetProcessTimes(h, &mut a, &mut b, &mut kernel, &mut user);
        let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
        let size = size_of_val(&m) as u32;
        let memory = GetProcessMemoryInfo(h, (&raw mut m).cast(), size);
        let _ = CloseHandle(h);
        times.and(memory).ok()?;
        Some((
            ticks(kernel) + ticks(user),
            m.PrivateWorkingSetSize as f32 / MB,
        ))
    }
}

fn owner(h: Option<HWND>) -> u32 {
    let mut pid = 0;
    if let Some(h) = h {
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    }
    pid
}

/// Splits `pid_12_luid_0x0_0x1_phys_0_eng_3_engtype_3D` into process and engine.
fn split_instance(name: &str) -> Option<(u32, &str)> {
    let (pid, engine) = name.strip_prefix("pid_")?.split_once('_')?;
    Some((pid.parse().ok()?, engine))
}

struct Gpu {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl Gpu {
    fn new() -> Option<Self> {
        unsafe {
            let (mut query, mut counter) = Default::default();
            let path = w!("\\GPU Engine(*)\\Utilization Percentage");
            let ok = PdhOpenQueryW(None, 0, &mut query) == 0
                && PdhAddEnglishCounterW(query, path, 0, &mut counter) == 0
                && PdhCollectQueryData(query) == 0;
            ok.then_some(Self { query, counter })
        }
    }

    /// Load of the whole computer and of each process.
    fn read(&self) -> (f32, HashMap<u32, f32>) {
        let mut each: HashMap<u32, f32> = HashMap::new();
        let mut engines: HashMap<String, f32> = HashMap::new();
        unsafe {
            PdhCollectQueryData(self.query);
            let (mut bytes, mut count) = (0, 0);
            PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                None,
            );
            // The names follow the items in the same buffer. u64 gives the right alignment.
            let mut buf = vec![0u64; (bytes as usize).div_ceil(8)];
            let items = buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if bytes == 0
                || PdhGetFormattedCounterArrayW(
                    self.counter,
                    PDH_FMT_DOUBLE,
                    &mut bytes,
                    &mut count,
                    Some(items),
                ) != 0
            {
                return (0.0, each);
            }
            for i in std::slice::from_raw_parts(items, count as usize) {
                let value = i.FmtValue.Anonymous.doubleValue as f32;
                if i.FmtValue.CStatus > 1 || value <= 0.0 {
                    continue;
                }
                let name = i.szName.to_string().unwrap_or_default();
                if let Some((pid, engine)) = split_instance(&name) {
                    let top = each.entry(pid).or_default();
                    *top = top.max(value);
                    *engines.entry(engine.to_owned()).or_default() += value;
                }
            }
        }
        let busiest = engines.values().copied().fold(0.0, f32::max);
        (busiest.min(100.0), each)
    }
}

pub fn run(out: Sender<Sample>, repaint: impl Fn()) {
    let gpu = Gpu::new();
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
    let mut system = system_times();
    let mut before: HashMap<u32, u64> = HashMap::new();
    let mut at = Instant::now();
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let now = system_times();
        let total = now.1.saturating_sub(system.1).max(1) as f32;
        let idle = now.0.saturating_sub(system.0) as f32;
        system = now;
        // FILETIME counts 100 ns steps.
        let span = at.elapsed().as_secs_f32() * 1e7 * cores;
        at = Instant::now();

        let mut memory = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        let _ = unsafe { GlobalMemoryStatusEx(&mut memory) };
        let gb = |b: u64| b as f32 / MB / 1024.0;
        let (gpu_total, gpu_each) = gpu.as_ref().map(Gpu::read).unwrap_or_default();

        let (tray, player) = (owner(ipc::tray()), owner(ipc::player()));
        let mut parts = Vec::new();
        let mut current = HashMap::new();
        for (pid, window) in our_processes() {
            let Some((cpu, ram_mb)) = process(pid) else {
                continue;
            };
            let part = match pid {
                _ if window => Part::Window,
                p if p == tray => Part::Tray,
                p if p == player => Part::Player,
                _ => Part::Converter,
            };
            let used = before.get(&pid).map_or(0, |b| cpu.saturating_sub(*b));
            current.insert(pid, cpu);
            parts.push((
                part,
                Usage {
                    cpu: used as f32 / span * 100.0,
                    ram_mb,
                    gpu: gpu_each.get(&pid).copied().unwrap_or(0.0),
                },
            ));
        }
        before = current;
        let sample = Sample {
            cpu: ((1.0 - idle / total) * 100.0).clamp(0.0, 100.0),
            ram_gb: gb(memory.ullTotalPhys - memory.ullAvailPhys),
            ram_total_gb: gb(memory.ullTotalPhys),
            gpu: gpu_total,
            parts,
            fps: ipc::fps(),
        };
        if out.send(sample).is_err() {
            return;
        }
        repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_instance_names() {
        let n = "pid_1234_luid_0x0_0xABC_phys_0_eng_0_engtype_3D";
        assert_eq!(
            split_instance(n),
            Some((1234, "luid_0x0_0xABC_phys_0_eng_0_engtype_3D"))
        );
        assert_eq!(split_instance("_Total"), None);
    }

    #[test]
    fn total_leaves_out_this_window() {
        let u = Usage {
            cpu: 1.0,
            ram_mb: 10.0,
            gpu: 5.0,
        };
        let s = Sample {
            parts: vec![(Part::Tray, u), (Part::Player, u), (Part::Window, u)],
            ..Default::default()
        };
        assert_eq!(s.wallpaper().ram_mb, 20.0);
    }
}
