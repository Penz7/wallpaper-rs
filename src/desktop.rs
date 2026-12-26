//! Places a window between the desktop icons and the static wallpaper.

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, Result, w};

use wallpaper_rs::ipc::{self, PLAYER_CLASS};

const WM_SET_PAUSED: u32 = WM_APP + 1;

static PAUSED: AtomicBool = AtomicBool::new(false);

/// Whether the tray process asked this player to hold the current frame.
pub fn paused() -> bool {
    PAUSED.load(Ordering::Relaxed)
}

/// Asks the player process to freeze or continue.
pub fn send_paused(paused: bool) {
    if let Some(h) = ipc::player() {
        let _ = unsafe { PostMessageW(Some(h), WM_SET_PAUSED, WPARAM(paused as usize), LPARAM(0)) };
    }
}

/// Asks the player process to exit.
pub fn send_close() {
    if let Some(h) = ipc::player() {
        let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_SET_PAUSED {
        PAUSED.store(wp.0 != 0, Ordering::Relaxed);
        return LRESULT(0);
    }
    if msg == WM_DESTROY {
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// Creates the wallpaper window over the given screen area.
///
/// Only the layout of recent Windows 11 builds is supported, where the icon
/// view stays a direct child of `Progman`.
pub fn create_window(area: RECT) -> Result<HWND> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), None)?;
        // Undocumented: asks Explorer to split the wallpaper from the icons.
        SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0xD),
            LPARAM(1),
            SMTO_NORMAL,
            1000,
            None,
        );
        let icons = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None)
            .map_err(|e| Error::new(e.code(), "desktop icon view is not a child of Progman"))?;

        let instance = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: PLAYER_CLASS,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(Error::from_thread());
        }

        let mut origin = POINT {
            x: area.left,
            y: area.top,
        };
        let _ = ScreenToClient(progman, &mut origin);
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            PLAYER_CLASS,
            w!("wallpaper-rs"),
            WS_CHILD | WS_DISABLED,
            origin.x,
            origin.y,
            w,
            h,
            Some(progman),
            None,
            Some(instance.into()),
            None,
        )?;
        SetLayeredWindowAttributes(hwnd, Default::default(), 255, LWA_ALPHA)?;
        // Directly below the icons, so above Explorer's own wallpaper WorkerW.
        SetWindowPos(
            hwnd,
            Some(icons),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )?;
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r)?;
        eprintln!(
            "window {:?} at {},{} - {},{}",
            hwnd.0, r.left, r.top, r.right, r.bottom
        );
        Ok(hwnd)
    }
}
