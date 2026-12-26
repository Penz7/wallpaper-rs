//! Connected monitors, in physical pixels.

use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::core::BOOL;

#[derive(Clone, Debug, Default)]
pub struct Monitor {
    /// Such as `\\.\DISPLAY1`.
    pub name: String,
    pub rect: RECT,
    /// Without the taskbar.
    pub work: RECT,
    pub primary: bool,
}

impl Monitor {
    pub fn size(&self) -> (u32, u32) {
        let r = self.rect;
        ((r.right - r.left) as u32, (r.bottom - r.top) as u32)
    }
}

unsafe extern "system" fn add(h: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    unsafe {
        if GetMonitorInfoW(h, (&raw mut info).cast::<MONITORINFO>()).as_bool() {
            let name = String::from_utf16_lossy(&info.szDevice);
            (*(lp.0 as *mut Vec<Monitor>)).push(Monitor {
                name: name.trim_end_matches('\0').to_owned(),
                rect: info.monitorInfo.rcMonitor,
                work: info.monitorInfo.rcWork,
                primary: info.monitorInfo.dwFlags & 1 != 0, // MONITORINFOF_PRIMARY
            });
        }
    }
    true.into()
}

/// The primary monitor comes first.
pub fn list() -> Vec<Monitor> {
    let mut v: Vec<Monitor> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&raw mut v as isize)) };
    v.sort_by_key(|m| (!m.primary, m.name.clone()));
    v
}

/// The monitor with this name, or the primary one if it is empty or unplugged.
pub fn find(name: &str) -> Monitor {
    let mut all = list();
    let i = all.iter().position(|m| m.name == name).unwrap_or(0);
    if all.is_empty() {
        Monitor::default()
    } else {
        all.swap_remove(i)
    }
}
