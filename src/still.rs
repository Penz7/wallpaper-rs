//! Pictures are handed to Windows itself, so showing one costs no memory here.

use std::path::Path;

use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    DWPOS_FILL, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH, DesktopWallpaper, IDesktopWallpaper,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, Result};

use wallpaper_rs::config::{self, Fit};
use wallpaper_rs::layout::Target;

/// Takes ownership of a string allocated by COM.
unsafe fn take(s: PWSTR) -> HSTRING {
    unsafe {
        let h = HSTRING::from_wide(s.as_wide());
        CoTaskMemFree(Some(s.0 as *const _));
        h
    }
}

/// Sets the picture on the target monitors, or across all of them.
pub fn apply(path: &str, targets: &[Target], span: bool, fit: Fit) -> Result<()> {
    unsafe {
        let dw: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let mut ids = Vec::new();
        for i in 0..dw.GetMonitorDevicePathCount()? {
            let id = take(dw.GetMonitorDevicePathAt(i)?);
            // Detached monitors are listed too, but have no rectangle.
            if let Ok(r) = dw.GetMonitorRECT(&id)
                && targets.iter().any(|t| t.monitor.rect == r)
            {
                ids.push(id);
            }
        }
        // Keep the pictures being replaced within reach.
        for id in &ids {
            if let Ok(old) = dw.GetWallpaper(id) {
                let old = take(old).to_string_lossy();
                if config::kind(&old) == Some(config::Kind::Image) && Path::new(&old).is_file() {
                    config::add_to_library(&[old]);
                }
            }
        }
        let file = HSTRING::from(path);
        if span || ids.is_empty() {
            dw.SetWallpaper(PCWSTR::null(), &file)?; // Null means every monitor.
        } else {
            for id in &ids {
                dw.SetWallpaper(id, &file)?;
            }
        }
        // Windows has a single placement for all monitors.
        let position = match fit {
            _ if span => DWPOS_SPAN,
            Fit::Fill => DWPOS_FILL,
            Fit::Whole => DWPOS_FIT,
            Fit::Stretch => DWPOS_STRETCH,
        };
        if dw.GetPosition()? != position {
            dw.SetPosition(position)?;
        }
        Ok(())
    }
}
