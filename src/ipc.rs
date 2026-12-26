//! How the three programs find and talk to each other.

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetPropW, PostMessageW, SW_RESTORE, SetForegroundWindow, SetPropW,
    ShowWindow, WM_APP,
};
use windows::core::{PCWSTR, w};

pub const TRAY_CLASS: PCWSTR = w!("WallpaperRsTray");
pub const PLAYER_CLASS: PCWSTR = w!("WallpaperRsWindow");
/// Title of the library window, the same in every language so it can be found.
pub const LIBRARY_TITLE: PCWSTR = w!("Wallpaper RS - Live Wallpaper");
const FPS_PROP: PCWSTR = w!("WallpaperRsFps");

/// A new file was chosen.
pub const WM_RELOAD: u32 = WM_APP + 3;
/// Settings were saved; a non-zero `wparam` means the player must restart.
pub const WM_SETTINGS: u32 = WM_APP + 4;
pub const WM_TOGGLE_PAUSE: u32 = WM_APP + 5;
pub const WM_LIBRARY_CLOSED: u32 = WM_APP + 6;

pub fn tray() -> Option<HWND> {
    unsafe { FindWindowW(TRAY_CLASS, None) }.ok()
}

/// Sends to the tray program; false if it is not running.
pub fn post_tray(msg: u32, wparam: usize) -> bool {
    tray().is_some_and(|h| unsafe { PostMessageW(Some(h), msg, WPARAM(wparam), LPARAM(0)) }.is_ok())
}

pub fn player() -> Option<HWND> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), None).ok()?;
        FindWindowExW(Some(progman), None, PLAYER_CLASS, None).ok()
    }
}

/// Brings an open library window to the front.
pub fn show_library() -> bool {
    unsafe {
        let Ok(h) = FindWindowW(None, LIBRARY_TITLE) else {
            return false;
        };
        let _ = ShowWindow(h, SW_RESTORE);
        let _ = SetForegroundWindow(h);
        true
    }
}

/// Published by the player on its own window. Stored off by one, since zero means unset.
pub fn set_fps(player: HWND, fps: f64) {
    let v = (fps * 10.0).round() as isize + 1;
    let _ = unsafe { SetPropW(player, FPS_PROP, Some(HANDLE(v as *mut _))) };
}

pub fn fps() -> Option<f32> {
    let v = unsafe { GetPropW(player()?, FPS_PROP) }.0 as isize;
    (v > 0).then(|| (v - 1) as f32 / 10.0)
}
